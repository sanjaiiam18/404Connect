use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use connect_protocol::{
    is_safe_filename, BinaryStreamHeader, FileTransferAcceptPayload, FileTransferCancelPayload,
    FileTransferCompletePayload, FileTransferProgressPayload, FileTransferRejectPayload,
    FileTransferRequestPayload, BINARY_FLAG_HAS_OFFSET, BINARY_FLAG_PULL, BINARY_FLAG_PUSH,
    BINARY_STREAM_HEADER_LEN,
};
use ring::digest::{Context as Sha256Context, SHA256};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::watch;
use tracing::{debug, info};
use uuid::Uuid;

use crate::error::CoreError;
use crate::sync_store::{SyncStore, TransferRecord};

pub const DEFAULT_CHUNK_SIZE: usize = 64 * 1024;
pub const MAX_TRANSFER_FILE_SIZE: u64 = 10 * 1024 * 1024 * 1024; // 10 GiB

#[derive(Debug, Clone)]
pub struct PendingOutboundFile {
    pub transfer_id: String,
    pub device_id: String,
    pub file_path: PathBuf,
    pub file_name: String,
    pub file_size: u64,
    pub sha256: String,
    pub batch_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PendingInboundFile {
    pub transfer_id: String,
    pub device_id: String,
    pub file_name: String,
    pub part_path: PathBuf,
    pub final_dir: PathBuf,
    pub file_size: u64,
    pub expected_sha256: String,
    pub resume_offset: u64,
    pub batch_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlSignal {
    Run,
    Pause,
    Cancel,
}

/// Manages active, paused, and historical wireless file transfers over `404B` mTLS streams.
pub struct FileTransferService {
    store: Arc<SyncStore>,
    outbound: Mutex<HashMap<String, PendingOutboundFile>>,
    inbound: Mutex<HashMap<String, PendingInboundFile>>,
    controls: Mutex<HashMap<String, watch::Sender<ControlSignal>>>,
}

impl FileTransferService {
    pub fn new(store: Arc<SyncStore>) -> Self {
        Self {
            store,
            outbound: Mutex::new(HashMap::new()),
            inbound: Mutex::new(HashMap::new()),
            controls: Mutex::new(HashMap::new()),
        }
    }

    pub fn register_control(&self, transfer_id: &str) -> watch::Receiver<ControlSignal> {
        let (tx, rx) = watch::channel(ControlSignal::Run);
        self.controls
            .lock()
            .expect("transfer controls mutex poisoned")
            .insert(transfer_id.to_owned(), tx);
        rx
    }

    pub fn signal_control(&self, transfer_id: &str, sig: ControlSignal) {
        if let Some(tx) = self
            .controls
            .lock()
            .expect("transfer controls mutex poisoned")
            .get(transfer_id)
        {
            let _ = tx.send(sig);
        }
    }

    pub fn remove_control(&self, transfer_id: &str) {
        self.controls
            .lock()
            .expect("transfer controls mutex poisoned")
            .remove(transfer_id);
    }

    /// Prepare a local regular file for outbound transfer (computes streaming SHA-256 without loading into RAM).
    pub fn prepare_outbound(
        &self,
        device_id: &str,
        file_path: &Path,
        local_tcp_port: u16,
        batch_id: Option<String>,
        direction_mode: &str,
    ) -> Result<(FileTransferRequestPayload, PendingOutboundFile), CoreError> {
        let meta = fs::symlink_metadata(file_path).map_err(|e| {
            CoreError::Validation(format!("cannot stat {}: {e}", file_path.display()))
        })?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(CoreError::Validation(format!(
                "only regular files can be transferred: {}",
                file_path.display()
            )));
        }
        let file_size = meta.len();
        if file_size > MAX_TRANSFER_FILE_SIZE {
            return Err(CoreError::Validation(format!(
                "file size {file_size} exceeds limit {MAX_TRANSFER_FILE_SIZE}"
            )));
        }
        let file_name = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| CoreError::Validation("invalid UTF-8 file name".into()))?
            .to_owned();
        if !is_safe_filename(&file_name) {
            return Err(CoreError::Validation(format!(
                "unsafe file name '{file_name}'"
            )));
        }

        let sha256 = compute_file_sha256(file_path)?;
        let transfer_id = Uuid::new_v4().to_string();
        let now = Utc::now().timestamp();
        let canonical = fs::canonicalize(file_path).unwrap_or_else(|_| file_path.to_path_buf());

        let pending = PendingOutboundFile {
            transfer_id: transfer_id.clone(),
            device_id: device_id.to_owned(),
            file_path: canonical.clone(),
            file_name: file_name.clone(),
            file_size,
            sha256: sha256.clone(),
            batch_id: batch_id.clone(),
        };
        self.outbound
            .lock()
            .expect("outbound transfer mutex poisoned")
            .insert(transfer_id.clone(), pending.clone());

        self.store.upsert_transfer(&TransferRecord {
            transfer_id: transfer_id.clone(),
            device_id: device_id.to_owned(),
            direction: "outbound".into(),
            file_name: file_name.clone(),
            local_path: canonical.display().to_string(),
            file_size,
            bytes_transferred: 0,
            expected_sha256: sha256.clone(),
            actual_sha256: Some(sha256.clone()),
            verified: false,
            state: "pending".into(),
            batch_id: batch_id.clone(),
            error: None,
            created_at: now,
            updated_at: now,
        })?;

        let req = FileTransferRequestPayload {
            transfer_id,
            file_name,
            file_size,
            sha256,
            stream_port: local_tcp_port,
            mime_type: guess_mime(&canonical),
            batch_id,
            chunk_size: Some(DEFAULT_CHUNK_SIZE as u32),
            direction_mode: Some(direction_mode.to_owned()),
        };

        Ok((req, pending))
    }

    pub fn get_outbound(&self, transfer_id: &str) -> Option<PendingOutboundFile> {
        self.outbound
            .lock()
            .expect("outbound transfer mutex poisoned")
            .get(transfer_id)
            .cloned()
    }

    pub fn get_inbound(&self, transfer_id: &str) -> Option<PendingInboundFile> {
        self.inbound
            .lock()
            .expect("inbound transfer mutex poisoned")
            .get(transfer_id)
            .cloned()
    }

    /// Re-arm an existing paused outbound transfer for resume.
    pub fn prepare_resume_outbound(
        &self,
        transfer_id: &str,
        local_tcp_port: u16,
    ) -> Result<(FileTransferRequestPayload, PendingOutboundFile), CoreError> {
        let rec = self
            .store
            .get_transfer(transfer_id)?
            .ok_or_else(|| CoreError::Validation(format!("transfer not found: {transfer_id}")))?;
        if rec.direction != "outbound" {
            return Err(CoreError::Validation(
                "only outbound transfers can be resumed from sender".into(),
            ));
        }
        let path = PathBuf::from(&rec.local_path);
        if !path.is_file() {
            return Err(CoreError::Validation(format!(
                "source file no longer exists: {}",
                path.display()
            )));
        }
        let pending = PendingOutboundFile {
            transfer_id: rec.transfer_id.clone(),
            device_id: rec.device_id.clone(),
            file_path: path.clone(),
            file_name: rec.file_name.clone(),
            file_size: rec.file_size,
            sha256: rec.expected_sha256.clone(),
            batch_id: rec.batch_id.clone(),
        };
        self.outbound
            .lock()
            .expect("outbound transfer mutex poisoned")
            .insert(rec.transfer_id.clone(), pending.clone());

        self.store
            .update_transfer_progress(&rec.transfer_id, rec.bytes_transferred, "pending", None)?;

        let req = FileTransferRequestPayload {
            transfer_id: rec.transfer_id,
            file_name: rec.file_name,
            file_size: rec.file_size,
            sha256: rec.expected_sha256,
            stream_port: local_tcp_port,
            mime_type: guess_mime(&path),
            batch_id: rec.batch_id,
            chunk_size: Some(DEFAULT_CHUNK_SIZE as u32),
            direction_mode: Some("pull".into()),
        };
        Ok((req, pending))
    }

    /// Validate an incoming `file.transfer.request`, check destination permissions & disk space,
    /// determine resume offset if a `.part` file exists, and return an `accept` payload.
    pub fn accept_inbound_request(
        &self,
        device_id: &str,
        req: &FileTransferRequestPayload,
        download_dir: &Path,
        local_tcp_port: u16,
    ) -> Result<(FileTransferAcceptPayload, PendingInboundFile), CoreError> {
        req.validate()?;
        if req.file_size > MAX_TRANSFER_FILE_SIZE {
            return Err(CoreError::Validation(format!(
                "file size {} exceeds maximum {}",
                req.file_size, MAX_TRANSFER_FILE_SIZE
            )));
        }

        fs::create_dir_all(download_dir)?;
        verify_dir_writable(download_dir)?;

        let part_path = download_dir.join(format!(".{}.{}.part", req.transfer_id, req.file_name));
        let mut resume_offset = if part_path.exists() {
            let len = fs::metadata(&part_path)?.len();
            if len <= req.file_size {
                len
            } else {
                // Corrupt partial file larger than target; restart cleanly.
                let _ = fs::remove_file(&part_path);
                0
            }
        } else {
            0
        };

        let needed = req.file_size.saturating_sub(resume_offset);
        if let Some(avail) = available_disk_bytes(download_dir) {
            if avail < needed.saturating_add(1024 * 1024) {
                return Err(CoreError::Validation(format!(
                    "insufficient disk space in {} (need {} bytes, have {} bytes)",
                    download_dir.display(),
                    needed,
                    avail
                )));
            }
        }

        // If previously completed/cancelled, ensure resume_offset is sane.
        if let Some(existing) = self.store.get_transfer(&req.transfer_id)? {
            if existing.state == "cancelled" {
                let _ = fs::remove_file(&part_path);
                resume_offset = 0;
            }
        }

        let now = Utc::now().timestamp();
        let pending = PendingInboundFile {
            transfer_id: req.transfer_id.clone(),
            device_id: device_id.to_owned(),
            file_name: req.file_name.clone(),
            part_path: part_path.clone(),
            final_dir: download_dir.to_path_buf(),
            file_size: req.file_size,
            expected_sha256: req.sha256.to_ascii_lowercase(),
            resume_offset,
            batch_id: req.batch_id.clone(),
        };
        self.inbound
            .lock()
            .expect("inbound transfer mutex poisoned")
            .insert(req.transfer_id.clone(), pending.clone());

        self.store.upsert_transfer(&TransferRecord {
            transfer_id: req.transfer_id.clone(),
            device_id: device_id.to_owned(),
            direction: "inbound".into(),
            file_name: req.file_name.clone(),
            local_path: part_path.display().to_string(),
            file_size: req.file_size,
            bytes_transferred: resume_offset,
            expected_sha256: req.sha256.to_ascii_lowercase(),
            actual_sha256: None,
            verified: false,
            state: "active".into(),
            batch_id: req.batch_id.clone(),
            error: None,
            created_at: now,
            updated_at: now,
        })?;

        let accept = FileTransferAcceptPayload {
            transfer_id: req.transfer_id.clone(),
            stream_port: local_tcp_port,
            resume_offset,
            chunk_size: req.chunk_size.unwrap_or(DEFAULT_CHUNK_SIZE as u32),
        };
        Ok((accept, pending))
    }

    pub fn record_rejected(&self, device_id: &str, req: &FileTransferRequestPayload, reason: &str) -> Result<(), CoreError> {
        let now = Utc::now().timestamp();
        self.store.upsert_transfer(&TransferRecord {
            transfer_id: req.transfer_id.clone(),
            device_id: device_id.to_owned(),
            direction: "inbound".into(),
            file_name: req.file_name.clone(),
            local_path: String::new(),
            file_size: req.file_size,
            bytes_transferred: 0,
            expected_sha256: req.sha256.clone(),
            actual_sha256: None,
            verified: false,
            state: "rejected".into(),
            batch_id: req.batch_id.clone(),
            error: Some(reason.to_owned()),
            created_at: now,
            updated_at: now,
        })
    }

    pub fn handle_remote_reject(&self, rej: &FileTransferRejectPayload) -> Result<(), CoreError> {
        self.outbound
            .lock()
            .expect("outbound transfer mutex poisoned")
            .remove(&rej.transfer_id);
        self.store
            .update_transfer_progress(&rej.transfer_id, 0, "rejected", Some(&rej.reason))
    }

    pub fn handle_cancel(&self, cancel: &FileTransferCancelPayload) -> Result<(), CoreError> {
        if cancel.pause_only {
            self.signal_control(&cancel.transfer_id, ControlSignal::Pause);
            if let Some(rec) = self.store.get_transfer(&cancel.transfer_id)? {
                self.store.update_transfer_progress(
                    &cancel.transfer_id,
                    rec.bytes_transferred,
                    "paused",
                    Some(&cancel.reason),
                )?;
            }
        } else {
            self.signal_control(&cancel.transfer_id, ControlSignal::Cancel);
            if let Some(inb) = self
                .inbound
                .lock()
                .expect("inbound transfer mutex poisoned")
                .remove(&cancel.transfer_id)
            {
                let _ = fs::remove_file(&inb.part_path);
            }
            self.outbound
                .lock()
                .expect("outbound transfer mutex poisoned")
                .remove(&cancel.transfer_id);
            if let Some(rec) = self.store.get_transfer(&cancel.transfer_id)? {
                self.store.update_transfer_progress(
                    &cancel.transfer_id,
                    rec.bytes_transferred,
                    "cancelled",
                    Some(&cancel.reason),
                )?;
            }
        }
        Ok(())
    }

    /// Receive bytes from a `404B` mTLS binary stream into `.part`, verify SHA-256, and finalize safely.
    pub async fn receive_from_stream<S: AsyncRead + Unpin>(
        &self,
        peer_id: &str,
        header: BinaryStreamHeader,
        stream: &mut S,
        mut progress_cb: impl FnMut(u64, u64),
    ) -> Result<FileTransferCompletePayload, CoreError> {
        let transfer_uuid = Uuid::from_bytes(header.transfer_id).to_string();
        let pending = self
            .get_inbound(&transfer_uuid)
            .ok_or_else(|| CoreError::Validation(format!("unknown inbound transfer {transfer_uuid}")))?;
        if pending.device_id != peer_id {
            return Err(CoreError::PermissionDenied(
                "transfer stream device_id mismatch".into(),
            ));
        }

        let offset = if (header.flags & BINARY_FLAG_HAS_OFFSET) != 0 {
            let mut off_buf = [0u8; 8];
            stream.read_exact(&mut off_buf).await?;
            u64::from_be_bytes(off_buf)
        } else {
            pending.resume_offset
        };

        let mut ctrl_rx = self.register_control(&transfer_uuid);
        let res = self
            .read_and_verify_into_part(
                &pending,
                offset,
                header.payload_len,
                stream,
                &mut ctrl_rx,
                &mut progress_cb,
            )
            .await;
        self.remove_control(&transfer_uuid);

        match res {
            Ok(complete) => {
                self.inbound
                    .lock()
                    .expect("inbound transfer mutex poisoned")
                    .remove(&transfer_uuid);
                Ok(complete)
            }
            Err(e) => {
                let msg = e.to_string();
                let current = fs::metadata(&pending.part_path).map(|m| m.len()).unwrap_or(0);
                let state = if matches!(*ctrl_rx.borrow(), ControlSignal::Pause) {
                    "paused"
                } else if matches!(*ctrl_rx.borrow(), ControlSignal::Cancel) {
                    let _ = fs::remove_file(&pending.part_path);
                    "cancelled"
                } else {
                    "failed"
                };
                let _ = self
                    .store
                    .update_transfer_progress(&transfer_uuid, current, state, Some(&msg));
                Err(e)
            }
        }
    }

    async fn read_and_verify_into_part<S: AsyncRead + Unpin>(
        &self,
        pending: &PendingInboundFile,
        offset: u64,
        expected_stream_len: u64,
        stream: &mut S,
        ctrl_rx: &mut watch::Receiver<ControlSignal>,
        progress_cb: &mut impl FnMut(u64, u64),
    ) -> Result<FileTransferCompletePayload, CoreError> {
        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&pending.part_path)?;
        let current_len = file.metadata()?.len();
        if offset > current_len {
            return Err(CoreError::Validation(format!(
                "invalid resume offset {offset} > local part length {current_len}"
            )));
        }
        file.set_len(offset)?;
        file.seek(SeekFrom::End(0))?;

        let mut remaining = expected_stream_len;
        let mut total_written = offset;
        let mut buf = vec![0u8; DEFAULT_CHUNK_SIZE];
        let mut last_reported = total_written;

        while remaining > 0 {
            match *ctrl_rx.borrow() {
                ControlSignal::Pause => {
                    file.flush()?;
                    return Err(CoreError::Validation("transfer paused".into()));
                }
                ControlSignal::Cancel => {
                    return Err(CoreError::Validation("transfer cancelled".into()));
                }
                ControlSignal::Run => {}
            }

            let to_read = (remaining as usize).min(buf.len());
            let n = stream.read(&mut buf[..to_read]).await?;
            if n == 0 {
                return Err(CoreError::Io(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "binary transfer stream ended prematurely",
                )));
            }
            file.write_all(&buf[..n])?;
            remaining -= n as u64;
            total_written += n as u64;

            if total_written - last_reported >= 256 * 1024 || remaining == 0 {
                last_reported = total_written;
                let _ = self.store.update_transfer_progress(
                    &pending.transfer_id,
                    total_written,
                    "active",
                    None,
                );
                progress_cb(total_written, pending.file_size);
            }
        }
        file.flush()?;
        drop(file);

        if total_written != pending.file_size {
            let err = format!(
                "size mismatch after transfer: expected {}, got {total_written}",
                pending.file_size
            );
            let _ = self.store.complete_transfer(
                &pending.transfer_id,
                total_written,
                &pending.part_path.display().to_string(),
                None,
                false,
                "failed",
                Some(&err),
            );
            return Err(CoreError::Validation(err));
        }

        let actual_sha = compute_file_sha256(&pending.part_path)?;
        if actual_sha != pending.expected_sha256 {
            let err = format!(
                "SHA-256 verification failed: expected {}, got {actual_sha}",
                pending.expected_sha256
            );
            let _ = fs::remove_file(&pending.part_path);
            let _ = self.store.complete_transfer(
                &pending.transfer_id,
                total_written,
                &pending.part_path.display().to_string(),
                Some(&actual_sha),
                false,
                "failed",
                Some(&err),
            );
            return Err(CoreError::Validation(err));
        }

        let final_path = unique_destination_path(&pending.final_dir, &pending.file_name);
        fs::rename(&pending.part_path, &final_path)?;

        // Never mark received files executable.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&final_path, fs::Permissions::from_mode(0o644));
        }

        self.store.complete_transfer(
            &pending.transfer_id,
            total_written,
            &final_path.display().to_string(),
            Some(&actual_sha),
            true,
            "completed",
            None,
        )?;

        info!(
            transfer_id = %pending.transfer_id,
            path = %final_path.display(),
            bytes = total_written,
            "inbound file transfer verified and saved"
        );

        Ok(FileTransferCompletePayload {
            transfer_id: pending.transfer_id.clone(),
            sha256: actual_sha,
            bytes_transferred: total_written,
            verified: true,
            error: None,
        })
    }

    /// Stream an outbound file over a `404B` mTLS binary stream from `resume_offset`.
    pub async fn send_to_stream<S: AsyncWrite + Unpin>(
        &self,
        peer_id: &str,
        transfer_id: &str,
        resume_offset: u64,
        write_push_header: bool,
        stream: &mut S,
        mut progress_cb: impl FnMut(u64, u64),
    ) -> Result<FileTransferProgressPayload, CoreError> {
        let pending = self
            .get_outbound(transfer_id)
            .ok_or_else(|| CoreError::Validation(format!("unknown outbound transfer {transfer_id}")))?;
        if pending.device_id != peer_id {
            return Err(CoreError::PermissionDenied(
                "outbound transfer peer mismatch".into(),
            ));
        }
        if resume_offset > pending.file_size {
            return Err(CoreError::Validation("resume_offset exceeds file_size".into()));
        }

        let uuid = Uuid::parse_str(transfer_id)
            .map_err(|e| CoreError::Validation(format!("invalid transfer UUID: {e}")))?;
        let remaining = pending.file_size - resume_offset;

        if write_push_header {
            let flags = if resume_offset > 0 {
                BINARY_FLAG_PUSH | BINARY_FLAG_HAS_OFFSET
            } else {
                BINARY_FLAG_PUSH
            };
            let hdr = BinaryStreamHeader {
                version: 1,
                flags,
                transfer_id: *uuid.as_bytes(),
                payload_len: remaining,
            };
            stream.write_all(&hdr.encode()).await?;
            if resume_offset > 0 {
                stream.write_all(&resume_offset.to_be_bytes()).await?;
            }
            stream.flush().await?;
        }

        let mut file = File::open(&pending.file_path)?;
        file.seek(SeekFrom::Start(resume_offset))?;

        let ctrl_rx = self.register_control(transfer_id);
        let mut buf = vec![0u8; DEFAULT_CHUNK_SIZE];
        let mut sent = resume_offset;
        let mut last_reported = sent;

        loop {
            match *ctrl_rx.borrow() {
                ControlSignal::Pause => {
                    self.remove_control(transfer_id);
                    let _ = self
                        .store
                        .update_transfer_progress(transfer_id, sent, "paused", Some("paused by user"));
                    return Err(CoreError::Validation("transfer paused".into()));
                }
                ControlSignal::Cancel => {
                    self.remove_control(transfer_id);
                    let _ = self.store.update_transfer_progress(
                        transfer_id,
                        sent,
                        "cancelled",
                        Some("cancelled by user"),
                    );
                    return Err(CoreError::Validation("transfer cancelled".into()));
                }
                ControlSignal::Run => {}
            }

            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            stream.write_all(&buf[..n]).await?;
            sent += n as u64;

            if sent - last_reported >= 256 * 1024 || sent == pending.file_size {
                last_reported = sent;
                let _ = self
                    .store
                    .update_transfer_progress(transfer_id, sent, "active", None);
                progress_cb(sent, pending.file_size);
            }
        }
        stream.flush().await?;
        self.remove_control(transfer_id);

        self.store.complete_transfer(
            transfer_id,
            sent,
            &pending.file_path.display().to_string(),
            Some(&pending.sha256),
            true,
            "completed",
            None,
        )?;
        self.outbound
            .lock()
            .expect("outbound transfer mutex poisoned")
            .remove(transfer_id);

        debug!(%transfer_id, sent, "outbound binary stream write finished");
        Ok(FileTransferProgressPayload {
            transfer_id: transfer_id.to_owned(),
            bytes_transferred: sent,
            total_bytes: pending.file_size,
            completed: true,
            state: Some("completed".into()),
        })
    }

    /// Pull an outbound file from a peer's `tcp_port` (`BINARY_FLAG_PULL`) and verify SHA-256.
    pub async fn pull_from_stream<S: AsyncRead + AsyncWrite + Unpin>(
        &self,
        peer_id: &str,
        transfer_id: &str,
        resume_offset: u64,
        stream: &mut S,
        progress_cb: impl FnMut(u64, u64),
    ) -> Result<FileTransferCompletePayload, CoreError> {
        let uuid = Uuid::parse_str(transfer_id)
            .map_err(|e| CoreError::Validation(format!("invalid transfer UUID: {e}")))?;
        let pull_hdr = BinaryStreamHeader {
            version: 1,
            flags: BINARY_FLAG_PULL,
            transfer_id: *uuid.as_bytes(),
            payload_len: resume_offset,
        };
        stream.write_all(&pull_hdr.encode()).await?;
        stream.flush().await?;

        let mut resp_buf = [0u8; BINARY_STREAM_HEADER_LEN];
        stream.read_exact(&mut resp_buf).await?;
        let resp_hdr = BinaryStreamHeader::decode(&resp_buf)?;
        if resp_hdr.transfer_id != *uuid.as_bytes() {
            return Err(CoreError::Validation(
                "pull response header transfer_id mismatch".into(),
            ));
        }

        self.receive_from_stream(peer_id, resp_hdr, stream, progress_cb)
            .await
    }
}

pub fn compute_file_sha256(path: &Path) -> Result<String, CoreError> {
    let mut file = File::open(path)?;
    let mut ctx = Sha256Context::new(&SHA256);
    let mut buf = vec![0u8; DEFAULT_CHUNK_SIZE];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        ctx.update(&buf[..n]);
    }
    Ok(hex::encode(ctx.finish().as_ref()))
}

fn verify_dir_writable(dir: &Path) -> Result<(), CoreError> {
    let probe = dir.join(format!(".404connect-write-probe-{}", Uuid::new_v4()));
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&probe)
        .map_err(|e| {
            CoreError::PermissionDenied(format!(
                "download directory '{}' is not writable: {e}",
                dir.display()
            ))
        })?;
    let _ = fs::remove_file(probe);
    Ok(())
}

fn available_disk_bytes(dir: &Path) -> Option<u64> {
    let out = std::process::Command::new("df")
        .arg("-B1")
        .arg("--output=avail")
        .arg(dir)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8(out.stdout).ok()?;
    text.lines().last()?.trim().parse::<u64>().ok()
}

fn unique_destination_path(dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(file_name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(file_name);
    let ext = p.extension().and_then(|e| e.to_str());
    for idx in 1..10_000 {
        let name = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({idx}).{e}"),
            _ => format!("{stem} ({idx})"),
        };
        let alt = dir.join(name);
        if !alt.exists() {
            return alt;
        }
    }
    dir.join(format!("{}-{file_name}", Uuid::new_v4()))
}

fn guess_mime(path: &Path) -> Option<String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())?
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "txt" | "log" | "md" => "text/plain",
        "json" => "application/json",
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "mp4" => "video/mp4",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    };
    Some(mime.to_owned())
}
