#pragma once

#include "DbusClient.h"

#include <QCheckBox>
#include <QComboBox>
#include <QDragEnterEvent>
#include <QDropEvent>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QMainWindow>
#include <QPushButton>
#include <QSpinBox>
#include <QStackedWidget>
#include <QTableWidget>
#include <QTimer>

namespace connect404 {

class MainWindow : public QMainWindow {
    Q_OBJECT
public:
    explicit MainWindow(DbusClient *client, bool enableSystemClipboard = true, QWidget *parent = nullptr);

    int currentPageIndex() const;
    void setCurrentPageIndex(int idx);
    QString selectedDeviceId() const;
    bool isDarkTheme() const { return m_darkTheme; }
    void setDarkTheme(bool dark);

protected:
    void dragEnterEvent(QDragEnterEvent *event) override;
    void dropEvent(QDropEvent *event) override;

public slots:
    void refreshAll();

private slots:
    void onLocalClipboardChanged();
    void onRemoteClipboardUpdated(const QString &deviceId, const QString &eventId, const QString &text, const QString &hash, const QString &origin);
    void onTransferProgress(const QString &transferId, const QString &deviceId, quint64 bytesTransferred, quint64 totalBytes, const QString &state);
    void onDeviceStatusUpdated(const QString &deviceId, bool online, qint32 batteryPercent, bool charging, const QString &model, qint64 lastSyncUnix, bool wifiConnected, qint32 signalDbm);
    void onMediaStateUpdated(const MediaStateInfo &state);
    void onUrlReceived(const QString &deviceId, const QString &eventId, const QString &url, const QString &title, bool requireConfirmation);
    void onTelephonyReceived(const QString &deviceId, const QString &eventId, const QString &kind, const QString &title, const QString &body, bool redacted, qint64 ts);
    void onStreamFrameReady(const QString &streamId, const QString &deviceId, const QString &kind, quint64 seq, quint16 width, quint16 height, quint64 latencyMs, double measuredFps);
    void onStreamingStopped(const QString &streamId, const QString &deviceId, const QString &kind, const QString &reason);
    void onRemoteInputStateChanged(const QString &sessionId, const QString &deviceId, bool active, qint64 expiresAtUnix, const QString &reason);

    void onDiscoverClicked();
    void onCreateQrClicked();
    void onCopyQrUriClicked();
    void onPairSelectedClicked();
    void onUnpairSelectedClicked();
    void onConnectSelectedClicked();
    void onDisconnectSelectedClicked();
    void onRenameSelectedClicked();
    void onMediaActionClicked(const QString &action);
    void onPushClipboardClicked();
    void onRequestClipboardClicked();
    void onClearClipboardHistoryClicked();
    void onSendFilesClicked();
    void onRetryTransferClicked();
    void onBrowseDownloadDirClicked();
    void onSavePreferencesClicked();
    void onRefreshStatusClicked();
    void onPauseTransferClicked();
    void onResumeTransferClicked();
    void onCancelTransferClicked();
    void onDismissNotificationClicked();
    void onShareUrlClicked();
    void onOpenSelectedUrlClicked();
    void onStartCameraClicked();
    void onStopCameraClicked();
    void onStartMirrorClicked();
    void onStopMirrorClicked();
    void onToggleMirrorFullscreenClicked();
    void onRequestRemoteInputClicked();
    void onStopRemoteInputClicked();

private:
    void buildUi();
    void applyTheme();
    QWidget *buildOverviewPage();
    QWidget *buildDevicesPage();
    QWidget *buildTransfersPage();
    QWidget *buildClipboardPage();
    QWidget *buildNotificationsPage();
    QWidget *buildMediaBrowserPage();
    QWidget *buildCameraPage();
    QWidget *buildScreenMirrorPage();
    QWidget *buildActivityPage();
    QWidget *buildSettingsPage();

    void populateDeviceSelector(const QVector<DeviceInfo> &devices);
    void loadPreferencesForSelection();
    void updateMediaWidgets(const MediaStateInfo &state, const MediaVolumeInfo &vol);
    void updateRemoteInputUi(const RemoteInputStateInfo &state);
    void renderStreamPreview(QLabel *label, const QByteArray &jpegBytes, const QString &fallbackText);
    void updateQrDisplay(const QString &uri);

    DbusClient *m_client = nullptr;
    bool m_systemClipboardEnabled = true;
    bool m_darkTheme = true;
    bool m_quietMode = false;
    QString m_lastRemoteClipboardText;
    QString m_selectedDeviceId;
    QString m_activeCameraStreamId;
    QString m_activeScreenStreamId;
    QString m_activeRemoteInputSessionId;
    bool m_mediaCurrentlyPlaying = false;

    QListWidget *m_navList = nullptr;
    QStackedWidget *m_pages = nullptr;
    QLabel *m_daemonBadge = nullptr;
    QLabel *m_bannerLabel = nullptr;

    // Overview & Devices
    QLabel *m_phoneSummaryLabel = nullptr;
    QLabel *m_batteryLabel = nullptr;
    QLabel *m_networkLabel = nullptr;
    QLabel *m_lastSyncLabel = nullptr;
    QLabel *m_overviewActivityLabel = nullptr;
    QLabel *m_localNodeLabel = nullptr;
    QTableWidget *m_devicesTable = nullptr;
    QLineEdit *m_pairCodeInput = nullptr;
    QLineEdit *m_renameInput = nullptr;
    QLineEdit *m_qrOutput = nullptr;
    QLabel *m_qrImageLabel = nullptr;
    QComboBox *m_deviceSelector = nullptr;

    // File Transfer
    QCheckBox *m_ftEnableCheck = nullptr;
    QCheckBox *m_ftAutoAcceptCheck = nullptr;
    QLineEdit *m_downloadDirEdit = nullptr;
    QTableWidget *m_transfersTable = nullptr;

    // Clipboard
    QCheckBox *m_clipEnableCheck = nullptr;
    QCheckBox *m_clipHistoryOptInCheck = nullptr;
    QSpinBox *m_clipMaxBytesSpin = nullptr;
    QLineEdit *m_clipDraftEdit = nullptr;
    QLabel *m_clipLatestLabel = nullptr;
    QTableWidget *m_clipHistoryTable = nullptr;

    // Notifications & Telephony
    QCheckBox *m_notifEnableCheck = nullptr;
    QCheckBox *m_notifBodyCheck = nullptr;
    QCheckBox *m_notifDismissCheck = nullptr;
    QCheckBox *m_notifQuietCheck = nullptr;
    QLineEdit *m_blockedPkgsEdit = nullptr;
    QTableWidget *m_notificationsTable = nullptr;
    QTableWidget *m_telephonyTable = nullptr;

    // Media & Browser URLs
    QLabel *m_mediaTrackLabel = nullptr;
    QLabel *m_mediaVolumeLabel = nullptr;
    QPushButton *m_mediaPrevBtn = nullptr;
    QPushButton *m_mediaPlayPauseBtn = nullptr;
    QPushButton *m_mediaNextBtn = nullptr;
    QPushButton *m_mediaVolDownBtn = nullptr;
    QPushButton *m_mediaVolUpBtn = nullptr;
    QLineEdit *m_urlInputEdit = nullptr;
    QLineEdit *m_urlTitleEdit = nullptr;
    QTableWidget *m_urlsTable = nullptr;

    // Camera
    QComboBox *m_camFacingCombo = nullptr;
    QComboBox *m_camResCombo = nullptr;
    QSpinBox *m_camFpsSpin = nullptr;
    QLabel *m_camProbeLabel = nullptr;
    QLabel *m_camStatsLabel = nullptr;
    QLabel *m_camPreviewLabel = nullptr;

    // Screen Mirror & Authorized Remote Input
    QComboBox *m_mirrorResCombo = nullptr;
    QSpinBox *m_mirrorQualitySpin = nullptr;
    QSpinBox *m_mirrorFpsSpin = nullptr;
    QLabel *m_mirrorStatsLabel = nullptr;
    QLabel *m_mirrorPreviewLabel = nullptr;
    QWidget *m_mirrorFullscreenWindow = nullptr;
    QLabel *m_mirrorFullscreenLabel = nullptr;
    QLabel *m_remoteInputStatusLabel = nullptr;
    QPushButton *m_remoteBackBtn = nullptr;
    QPushButton *m_remoteHomeBtn = nullptr;
    QPushButton *m_remoteRecentsBtn = nullptr;
    QPushButton *m_remoteTapCenterBtn = nullptr;
    QPushButton *m_remoteStopBtn = nullptr;

    // Activity & Settings
    QLabel *m_diagSummaryLabel = nullptr;
    QLabel *m_securityIdentityLabel = nullptr;
    QTableWidget *m_eventsTable = nullptr;
    QComboBox *m_themeCombo = nullptr;
    QCheckBox *m_statusEnableCheck = nullptr;
    QCheckBox *m_pluginClipboard = nullptr;
    QCheckBox *m_pluginFiles = nullptr;
    QCheckBox *m_pluginNotifs = nullptr;
    QCheckBox *m_pluginBattery = nullptr;
    QCheckBox *m_pluginMedia = nullptr;
    QCheckBox *m_pluginBrowser = nullptr;
    QCheckBox *m_pluginTelephony = nullptr;
    QCheckBox *m_pluginCamera = nullptr;
    QCheckBox *m_pluginScreen = nullptr;
    QCheckBox *m_pluginRemoteInput = nullptr;

    QTimer *m_refreshTimer = nullptr;
};

} // namespace connect404
