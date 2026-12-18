#pragma once

#include <QDBusArgument>
#include <QDBusConnection>
#include <QDBusInterface>
#include <QDBusMetaType>
#include <QObject>
#include <QString>
#include <QStringList>
#include <QVector>

namespace connect404 {

struct DeviceInfo {
    QString deviceId;
    QString deviceName;
    QString deviceType;
    QString connectionState;
    qint64 lastSeenUnix = 0;
    bool paired = false;
    bool revoked = false;
    QStringList capabilities;
    QString certFingerprint;
    QStringList addresses;
};

struct ConnectionStatus {
    QString deviceId;
    QString deviceName;
    QString certFingerprint;
    quint16 tcpPort = 0;
    quint16 udpPort = 0;
    quint32 totalKnownDevices = 0;
    quint32 pairedDevices = 0;
    quint32 connectedDevices = 0;
    QStringList enabledPlugins;
};

struct PluginStatus {
    QString name;
    QString description;
    bool enabled = false;
};

struct TransferInfo {
    QString transferId;
    QString deviceId;
    QString direction;
    QString fileName;
    QString localPath;
    quint64 fileSize = 0;
    quint64 bytesTransferred = 0;
    QString expectedSha256;
    bool verified = false;
    QString state;
    QString error;
    qint64 updatedAt = 0;
};

struct NotificationInfo {
    QString notificationId;
    QString deviceId;
    QString appName;
    QString packageName;
    QString title;
    QString bodyPreview;
    bool dismissed = false;
    bool privacyRedacted = false;
    qint64 postedAt = 0;
};

struct DeviceStatusInfo {
    QString deviceId;
    bool online = false;
    qint32 batteryPercent = -1;
    bool charging = false;
    QString deviceModel;
    QString connectionState;
    qint64 lastSyncUnix = 0;
    bool wifiConnected = false;
    qint32 signalStrengthDbm = 0;
    QStringList activePlugins;
};

struct SyncEventInfo {
    QString eventId;
    QString sourceDeviceId;
    QString destinationDeviceId;
    QString eventType;
    qint64 timestampUnix = 0;
    QString direction;
    QString status;
    QString summary;
};

struct SyncPreferencesInfo {
    QString deviceId;
    bool clipboardEnabled = true;
    quint32 clipboardMaxBytes = 32768;
    bool fileTransferEnabled = true;
    QString downloadDir;
    bool autoAcceptFiles = true;
    bool notificationsEnabled = true;
    bool notificationShowBody = true;
    bool notificationSyncDismiss = true;
    QStringList blockedPackages;
    bool deviceStatusEnabled = true;
};

struct MediaStateInfo {
    QString deviceId;
    bool supported = false;
    QString playerName;
    QString title;
    QString artist;
    QString album;
    QString playbackState = QStringLiteral("stopped");
    quint64 positionMs = 0;
    quint64 durationMs = 0;
    bool canPlay = false;
    bool canPause = false;
    bool canNext = false;
    bool canPrevious = false;
};

struct MediaVolumeInfo {
    bool canAdjustVolume = false;
    qint32 volumePercent = -1;
};

struct SharedUrlInfo {
    QString eventId;
    QString deviceId;
    QString direction;
    QString url;
    QString title;
    bool opened = false;
    qint64 timestampUnix = 0;
};

struct TelephonyEventInfo {
    QString eventId;
    QString deviceId;
    QString kind;
    QString title;
    QString body;
    bool privacyRedacted = false;
    qint64 timestampUnix = 0;
};

struct StreamingSessionInfo {
    QString streamId;
    QString deviceId;
    QString kind;
    bool active = false;
    quint16 width = 0;
    quint16 height = 0;
    quint8 targetFps = 0;
    double measuredFps = 0.0;
    quint64 latencyMs = 0;
    quint64 seq = 0;
};

struct StreamFrameInfo {
    quint64 seq = 0;
    quint16 width = 0;
    quint16 height = 0;
    quint64 latencyMs = 0;
    double measuredFps = 0.0;
    QByteArray jpegBytes;
};

struct CameraProbeInfo {
    bool pipewireAvailable = false;
    QStringList v4l2Devices;
};

struct RemoteInputStateInfo {
    QString sessionId;
    QString deviceId;
    bool active = false;
    qint64 expiresAtUnix = 0;
    QString reason;
};

struct ClipboardHistoryItemInfo {
    QString direction;
    QString text;
    qint64 timestampUnix = 0;
};

void registerDbusTypes();

class DbusClient : public QObject {
    Q_OBJECT
public:
    explicit DbusClient(
        const QString &serviceName = QStringLiteral("org._404OS.Connect"),
        QObject *parent = nullptr);

    QString serviceName() const { return m_serviceName; }
    bool isDaemonAvailable() const;

    bool getConnectionStatus(ConnectionStatus &out, QString *errOut = nullptr);
    QVector<DeviceInfo> getDevices(QString *errOut = nullptr);
    QVector<PluginStatus> listPlugins(QString *errOut = nullptr);
    bool setPluginEnabled(const QString &name, bool enabled, QString *errOut = nullptr);

    bool discoverDevices(QString *errOut = nullptr);
    QString createPairingQr(QString *errOut = nullptr);
    QString pairWithQr(const QString &qrUri, QString *errOut = nullptr);
    QString pairDevice(const QString &deviceId, const QString &code, QString *errOut = nullptr);
    bool unpairDevice(const QString &deviceId, QString *errOut = nullptr);
    bool connectDevice(const QString &deviceId, QString *errOut = nullptr);
    bool disconnectDevice(const QString &deviceId, QString *errOut = nullptr);

    QString pushClipboard(const QString &deviceId, const QString &text, QString *errOut = nullptr);
    bool requestClipboardSync(const QString &deviceId, QString *errOut = nullptr);

    QStringList sendFiles(const QString &deviceId, const QStringList &paths, QString *errOut = nullptr);
    bool pauseTransfer(const QString &transferId, QString *errOut = nullptr);
    bool resumeTransfer(const QString &transferId, QString *errOut = nullptr);
    bool cancelTransfer(const QString &transferId, const QString &reason, QString *errOut = nullptr);
    QVector<TransferInfo> listTransfers(quint32 limit = 100, QString *errOut = nullptr);

    bool dismissNotification(const QString &deviceId, const QString &notificationId, QString *errOut = nullptr);
    QVector<NotificationInfo> listNotifications(quint32 limit = 100, QString *errOut = nullptr);

    bool requestDeviceStatus(const QString &deviceId, QString *errOut = nullptr);
    QVector<DeviceStatusInfo> listDeviceStatuses(QString *errOut = nullptr);
    QVector<SyncEventInfo> listSyncEvents(quint32 limit = 100, QString *errOut = nullptr);

    bool getSyncPreferences(const QString &deviceId, SyncPreferencesInfo &out, QString *errOut = nullptr);
    bool setSyncPreferences(const SyncPreferencesInfo &prefs, QString *errOut = nullptr);

    bool getMediaState(const QString &deviceId, MediaStateInfo &out, QString *errOut = nullptr);
    bool sendMediaControl(const QString &deviceId, const QString &action, QString *errOut = nullptr);
    bool requestMediaState(const QString &deviceId, QString *errOut = nullptr);
    bool getMediaVolumeState(const QString &deviceId, MediaVolumeInfo &out, QString *errOut = nullptr);
    bool sendMediaVolume(const QString &deviceId, const QString &action, qint32 value = -1, QString *errOut = nullptr);

    bool renameDevice(const QString &deviceId, const QString &newName, QString *errOut = nullptr);

    bool getClipboardHistoryEnabled(bool &out, QString *errOut = nullptr);
    bool setClipboardHistoryEnabled(bool enabled, QString *errOut = nullptr);
    QVector<ClipboardHistoryItemInfo> listClipboardHistory(QString *errOut = nullptr);
    bool clearClipboardHistory(QString *errOut = nullptr);

    QString shareUrl(const QString &deviceId, const QString &url, const QString &title = QString(), QString *errOut = nullptr);
    QVector<SharedUrlInfo> listSharedUrls(quint32 limit = 50, QString *errOut = nullptr);
    QVector<TelephonyEventInfo> listTelephonyEvents(quint32 limit = 50, QString *errOut = nullptr);

    QString startCameraStream(const QString &deviceId, const QString &facing, quint16 width, quint16 height, quint8 fps, quint8 quality, QString *errOut = nullptr);
    bool stopCameraStream(const QString &deviceId, const QString &streamId, QString *errOut = nullptr);
    QString startScreenMirror(const QString &deviceId, quint16 width, quint16 height, quint8 fps, quint8 quality, QString *errOut = nullptr);
    bool stopScreenMirror(const QString &deviceId, const QString &streamId, QString *errOut = nullptr);
    QVector<StreamingSessionInfo> listStreamingSessions(QString *errOut = nullptr);
    bool getLatestStreamFrame(const QString &streamId, StreamFrameInfo &out, QString *errOut = nullptr);
    bool probeVirtualCamera(CameraProbeInfo &out, QString *errOut = nullptr);

    QString requestRemoteInput(const QString &deviceId, const QString &reason, quint64 ttlSecs, QString *errOut = nullptr);
    bool sendRemoteInput(const QString &deviceId, const QString &sessionId, const QString &kind, double xNorm, double yNorm, double dx = 0.0, double dy = 0.0, const QString &text = QString(), const QString &keyCode = QString(), QString *errOut = nullptr);
    bool stopRemoteInput(const QString &deviceId, const QString &sessionId, const QString &reason, QString *errOut = nullptr);
    bool getRemoteInputState(const QString &deviceId, RemoteInputStateInfo &out, QString *errOut = nullptr);

signals:
    void daemonStateChanged();
    void clipboardUpdated(const QString &deviceId, const QString &eventId, const QString &text, const QString &hash, const QString &origin);
    void transferStarted(const QString &transferId, const QString &deviceId, const QString &fileName, quint64 totalBytes);
    void transferProgress(const QString &transferId, const QString &deviceId, quint64 bytesTransferred, quint64 totalBytes, const QString &state);
    void transferCompleted(const QString &transferId, const QString &deviceId, bool success);
    void notificationReceived(const QString &deviceId, const QString &notificationId, const QString &appName, const QString &packageName, const QString &title, const QString &body, qint64 postedAt, bool redacted);
    void notificationDismissed(const QString &deviceId, const QString &notificationId, const QString &reason);
    void deviceStatusUpdated(const QString &deviceId, bool online, qint32 batteryPercent, bool charging, const QString &model, qint64 lastSyncUnix, bool wifiConnected, qint32 signalDbm);
    void mediaStateUpdated(const MediaStateInfo &state);
    void urlReceived(const QString &deviceId, const QString &eventId, const QString &url, const QString &title, bool requireConfirmation);
    void telephonyEventReceived(const QString &deviceId, const QString &eventId, const QString &kind, const QString &title, const QString &body, bool privacyRedacted, qint64 timestampUnix);
    void streamingStarted(const QString &streamId, const QString &deviceId, const QString &kind, quint16 width, quint16 height, quint8 fps);
    void streamingStopped(const QString &streamId, const QString &deviceId, const QString &kind, const QString &reason);
    void streamFrameReady(const QString &streamId, const QString &deviceId, const QString &kind, quint64 seq, quint16 width, quint16 height, quint64 latencyMs, double measuredFps);
    void remoteInputStateChanged(const QString &sessionId, const QString &deviceId, bool active, qint64 expiresAtUnix, const QString &reason);

private slots:
    void onDbusDeviceChanged();
    void onDbusClipboardUpdated(const QString &deviceId, const QString &eventId, const QString &text, const QString &hash, const QString &origin);
    void onDbusTransferStarted(const QString &transferId, const QString &deviceId, const QString &fileName, quint64 totalBytes);
    void onDbusTransferProgress(const QString &transferId, const QString &deviceId, quint64 bytesTransferred, quint64 totalBytes, const QString &state);
    void onDbusTransferCompleted(const QString &transferId, const QString &deviceId, bool success);
    void onDbusNotificationReceived(const QString &deviceId, const QString &notificationId, const QString &appName, const QString &packageName, const QString &title, const QString &body, qint64 postedAt, bool redacted);
    void onDbusNotificationDismissed(const QString &deviceId, const QString &notificationId, const QString &reason);
    void onDbusDeviceStatusUpdated(const QString &deviceId, bool online, qint32 batteryPercent, bool charging, const QString &model, qint64 lastSyncUnix, bool wifiConnected, qint32 signalDbm);
    void onDbusMediaStateUpdated(const QString &deviceId, bool supported, const QString &playerName, const QString &title, const QString &artist, const QString &album, const QString &playbackState, quint64 positionMs, quint64 durationMs, bool canPlay, bool canPause, bool canNext, bool canPrevious);
    void onDbusUrlReceived(const QString &deviceId, const QString &eventId, const QString &url, const QString &title, bool requireConfirmation);
    void onDbusTelephonyEventReceived(const QString &deviceId, const QString &eventId, const QString &kind, const QString &title, const QString &body, bool privacyRedacted, qint64 timestampUnix);
    void onDbusStreamingStarted(const QString &streamId, const QString &deviceId, const QString &kind, quint16 width, quint16 height, quint8 fps);
    void onDbusStreamingStopped(const QString &streamId, const QString &deviceId, const QString &kind, const QString &reason);
    void onDbusStreamFrameReady(const QString &streamId, const QString &deviceId, const QString &kind, quint64 seq, quint16 width, quint16 height, quint64 latencyMs, double measuredFps);
    void onDbusRemoteInputStateChanged(const QString &sessionId, const QString &deviceId, bool active, qint64 expiresAtUnix, const QString &reason);

private:
    QDBusInterface makeInterface() const;
    QString m_serviceName;
};

} // namespace connect404

Q_DECLARE_METATYPE(connect404::DeviceInfo)
Q_DECLARE_METATYPE(connect404::ConnectionStatus)
Q_DECLARE_METATYPE(connect404::PluginStatus)
Q_DECLARE_METATYPE(connect404::TransferInfo)
Q_DECLARE_METATYPE(connect404::NotificationInfo)
Q_DECLARE_METATYPE(connect404::DeviceStatusInfo)
Q_DECLARE_METATYPE(connect404::SyncEventInfo)
Q_DECLARE_METATYPE(connect404::SyncPreferencesInfo)
Q_DECLARE_METATYPE(connect404::MediaStateInfo)
Q_DECLARE_METATYPE(connect404::SharedUrlInfo)
Q_DECLARE_METATYPE(connect404::TelephonyEventInfo)
Q_DECLARE_METATYPE(connect404::StreamingSessionInfo)
Q_DECLARE_METATYPE(connect404::ClipboardHistoryItemInfo)
