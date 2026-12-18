#include "DbusClient.h"

#include <QDBusConnectionInterface>
#include <QDBusMessage>
#include <QDBusReply>

namespace connect404 {

static const char *kObjectPath = "/org/404OS/Connect";
static const char *kInterfaceName = "org._404OS.Connect.Manager";

QDBusArgument &operator<<(QDBusArgument &arg, const DeviceInfo &d) {
    arg.beginStructure();
    arg << d.deviceId << d.deviceName << d.deviceType << d.connectionState
        << d.lastSeenUnix << d.paired << d.revoked << d.capabilities
        << d.certFingerprint << d.addresses;
    arg.endStructure();
    return arg;
}

const QDBusArgument &operator>>(const QDBusArgument &arg, DeviceInfo &d) {
    arg.beginStructure();
    arg >> d.deviceId >> d.deviceName >> d.deviceType >> d.connectionState
        >> d.lastSeenUnix >> d.paired >> d.revoked >> d.capabilities
        >> d.certFingerprint >> d.addresses;
    arg.endStructure();
    return arg;
}

QDBusArgument &operator<<(QDBusArgument &arg, const ConnectionStatus &s) {
    arg.beginStructure();
    arg << s.deviceId << s.deviceName << s.certFingerprint << s.tcpPort
        << s.udpPort << s.totalKnownDevices << s.pairedDevices
        << s.connectedDevices << s.enabledPlugins;
    arg.endStructure();
    return arg;
}

const QDBusArgument &operator>>(const QDBusArgument &arg, ConnectionStatus &s) {
    arg.beginStructure();
    arg >> s.deviceId >> s.deviceName >> s.certFingerprint >> s.tcpPort
        >> s.udpPort >> s.totalKnownDevices >> s.pairedDevices
        >> s.connectedDevices >> s.enabledPlugins;
    arg.endStructure();
    return arg;
}

QDBusArgument &operator<<(QDBusArgument &arg, const PluginStatus &p) {
    arg.beginStructure();
    arg << p.name << p.description << p.enabled;
    arg.endStructure();
    return arg;
}

const QDBusArgument &operator>>(const QDBusArgument &arg, PluginStatus &p) {
    arg.beginStructure();
    arg >> p.name >> p.description >> p.enabled;
    arg.endStructure();
    return arg;
}

QDBusArgument &operator<<(QDBusArgument &arg, const TransferInfo &t) {
    arg.beginStructure();
    arg << t.transferId << t.deviceId << t.direction << t.fileName
        << t.localPath << t.fileSize << t.bytesTransferred << t.expectedSha256
        << t.verified << t.state << t.error << t.updatedAt;
    arg.endStructure();
    return arg;
}

const QDBusArgument &operator>>(const QDBusArgument &arg, TransferInfo &t) {
    arg.beginStructure();
    arg >> t.transferId >> t.deviceId >> t.direction >> t.fileName
        >> t.localPath >> t.fileSize >> t.bytesTransferred >> t.expectedSha256
        >> t.verified >> t.state >> t.error >> t.updatedAt;
    arg.endStructure();
    return arg;
}

QDBusArgument &operator<<(QDBusArgument &arg, const NotificationInfo &n) {
    arg.beginStructure();
    arg << n.notificationId << n.deviceId << n.appName << n.packageName
        << n.title << n.bodyPreview << n.dismissed << n.privacyRedacted << n.postedAt;
    arg.endStructure();
    return arg;
}

const QDBusArgument &operator>>(const QDBusArgument &arg, NotificationInfo &n) {
    arg.beginStructure();
    arg >> n.notificationId >> n.deviceId >> n.appName >> n.packageName
        >> n.title >> n.bodyPreview >> n.dismissed >> n.privacyRedacted >> n.postedAt;
    arg.endStructure();
    return arg;
}

QDBusArgument &operator<<(QDBusArgument &arg, const DeviceStatusInfo &s) {
    arg.beginStructure();
    arg << s.deviceId << s.online << s.batteryPercent << s.charging
        << s.deviceModel << s.connectionState << s.lastSyncUnix
        << s.wifiConnected << s.signalStrengthDbm << s.activePlugins;
    arg.endStructure();
    return arg;
}

const QDBusArgument &operator>>(const QDBusArgument &arg, DeviceStatusInfo &s) {
    arg.beginStructure();
    arg >> s.deviceId >> s.online >> s.batteryPercent >> s.charging
        >> s.deviceModel >> s.connectionState >> s.lastSyncUnix
        >> s.wifiConnected >> s.signalStrengthDbm >> s.activePlugins;
    arg.endStructure();
    return arg;
}

QDBusArgument &operator<<(QDBusArgument &arg, const SyncEventInfo &e) {
    arg.beginStructure();
    arg << e.eventId << e.sourceDeviceId << e.destinationDeviceId << e.eventType
        << e.timestampUnix << e.direction << e.status << e.summary;
    arg.endStructure();
    return arg;
}

const QDBusArgument &operator>>(const QDBusArgument &arg, SyncEventInfo &e) {
    arg.beginStructure();
    arg >> e.eventId >> e.sourceDeviceId >> e.destinationDeviceId >> e.eventType
        >> e.timestampUnix >> e.direction >> e.status >> e.summary;
    arg.endStructure();
    return arg;
}

QDBusArgument &operator<<(QDBusArgument &arg, const SyncPreferencesInfo &p) {
    arg.beginStructure();
    arg << p.deviceId << p.clipboardEnabled << p.clipboardMaxBytes
        << p.fileTransferEnabled << p.downloadDir << p.autoAcceptFiles
        << p.notificationsEnabled << p.notificationShowBody
        << p.notificationSyncDismiss << p.blockedPackages << p.deviceStatusEnabled;
    arg.endStructure();
    return arg;
}

const QDBusArgument &operator>>(const QDBusArgument &arg, SyncPreferencesInfo &p) {
    arg.beginStructure();
    arg >> p.deviceId >> p.clipboardEnabled >> p.clipboardMaxBytes
        >> p.fileTransferEnabled >> p.downloadDir >> p.autoAcceptFiles
        >> p.notificationsEnabled >> p.notificationShowBody
        >> p.notificationSyncDismiss >> p.blockedPackages >> p.deviceStatusEnabled;
    arg.endStructure();
    return arg;
}

void registerDbusTypes() {
    qDBusRegisterMetaType<DeviceInfo>();
    qDBusRegisterMetaType<QVector<DeviceInfo>>();
    qDBusRegisterMetaType<ConnectionStatus>();
    qDBusRegisterMetaType<PluginStatus>();
    qDBusRegisterMetaType<QVector<PluginStatus>>();
    qDBusRegisterMetaType<TransferInfo>();
    qDBusRegisterMetaType<QVector<TransferInfo>>();
    qDBusRegisterMetaType<NotificationInfo>();
    qDBusRegisterMetaType<QVector<NotificationInfo>>();
    qDBusRegisterMetaType<DeviceStatusInfo>();
    qDBusRegisterMetaType<QVector<DeviceStatusInfo>>();
    qDBusRegisterMetaType<SyncEventInfo>();
    qDBusRegisterMetaType<QVector<SyncEventInfo>>();
    qDBusRegisterMetaType<SyncPreferencesInfo>();
}

QDBusArgument &operator<<(QDBusArgument &arg, const SharedUrlInfo &u) {
    arg.beginStructure();
    arg << u.eventId << u.deviceId << u.direction << u.url << u.title << u.opened << u.timestampUnix;
    arg.endStructure();
    return arg;
}

const QDBusArgument &operator>>(const QDBusArgument &arg, SharedUrlInfo &u) {
    arg.beginStructure();
    arg >> u.eventId >> u.deviceId >> u.direction >> u.url >> u.title >> u.opened >> u.timestampUnix;
    arg.endStructure();
    return arg;
}

QDBusArgument &operator<<(QDBusArgument &arg, const TelephonyEventInfo &t) {
    arg.beginStructure();
    arg << t.eventId << t.deviceId << t.kind << t.title << t.body << t.privacyRedacted << t.timestampUnix;
    arg.endStructure();
    return arg;
}

const QDBusArgument &operator>>(const QDBusArgument &arg, TelephonyEventInfo &t) {
    arg.beginStructure();
    arg >> t.eventId >> t.deviceId >> t.kind >> t.title >> t.body >> t.privacyRedacted >> t.timestampUnix;
    arg.endStructure();
    return arg;
}

QDBusArgument &operator<<(QDBusArgument &arg, const StreamingSessionInfo &s) {
    arg.beginStructure();
    arg << s.streamId << s.deviceId << s.kind << s.active << s.width << s.height
        << s.targetFps << s.measuredFps << s.latencyMs << s.seq;
    arg.endStructure();
    return arg;
}

const QDBusArgument &operator>>(const QDBusArgument &arg, StreamingSessionInfo &s) {
    arg.beginStructure();
    arg >> s.streamId >> s.deviceId >> s.kind >> s.active >> s.width >> s.height
        >> s.targetFps >> s.measuredFps >> s.latencyMs >> s.seq;
    arg.endStructure();
    return arg;
}

QDBusArgument &operator<<(QDBusArgument &arg, const ClipboardHistoryItemInfo &c) {
    arg.beginStructure();
    arg << c.direction << c.text << c.timestampUnix;
    arg.endStructure();
    return arg;
}

const QDBusArgument &operator>>(const QDBusArgument &arg, ClipboardHistoryItemInfo &c) {
    arg.beginStructure();
    arg >> c.direction >> c.text >> c.timestampUnix;
    arg.endStructure();
    return arg;
}

static void registerPhase5DbusTypes() {
    static bool registered = false;
    if (registered) return;
    registered = true;
    qDBusRegisterMetaType<SharedUrlInfo>();
    qDBusRegisterMetaType<QVector<SharedUrlInfo>>();
    qDBusRegisterMetaType<TelephonyEventInfo>();
    qDBusRegisterMetaType<QVector<TelephonyEventInfo>>();
    qDBusRegisterMetaType<StreamingSessionInfo>();
    qDBusRegisterMetaType<QVector<StreamingSessionInfo>>();
    qDBusRegisterMetaType<ClipboardHistoryItemInfo>();
    qDBusRegisterMetaType<QVector<ClipboardHistoryItemInfo>>();
}

DbusClient::DbusClient(const QString &serviceName, QObject *parent)
    : QObject(parent), m_serviceName(serviceName) {
    registerDbusTypes();
    registerPhase5DbusTypes();
    auto bus = QDBusConnection::sessionBus();
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "DeviceDiscovered", this, SLOT(onDbusDeviceChanged()));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "DeviceConnected", this, SLOT(onDbusDeviceChanged()));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "DeviceDisconnected", this, SLOT(onDbusDeviceChanged()));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "PairingRequested", this, SLOT(onDbusDeviceChanged()));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "ClipboardUpdated", this, SLOT(onDbusClipboardUpdated(QString,QString,QString,QString,QString)));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "TransferStarted", this, SLOT(onDbusTransferStarted(QString,QString,QString,quint64)));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "TransferProgress", this, SLOT(onDbusTransferProgress(QString,QString,quint64,quint64,QString)));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "TransferCompleted", this, SLOT(onDbusTransferCompleted(QString,QString,bool)));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "NotificationReceived", this, SLOT(onDbusNotificationReceived(QString,QString,QString,QString,QString,QString,qint64,bool)));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "NotificationDismissed", this, SLOT(onDbusNotificationDismissed(QString,QString,QString)));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "DeviceStatusUpdated", this, SLOT(onDbusDeviceStatusUpdated(QString,bool,qint32,bool,QString,qint64,bool,qint32)));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "MediaStateUpdated", this, SLOT(onDbusMediaStateUpdated(QString,bool,QString,QString,QString,QString,QString,quint64,quint64,bool,bool,bool,bool)));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "UrlReceived", this, SLOT(onDbusUrlReceived(QString,QString,QString,QString,bool)));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "TelephonyEventReceived", this, SLOT(onDbusTelephonyEventReceived(QString,QString,QString,QString,QString,bool,qint64)));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "StreamingStarted", this, SLOT(onDbusStreamingStarted(QString,QString,QString,quint16,quint16,quint8)));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "StreamingStopped", this, SLOT(onDbusStreamingStopped(QString,QString,QString,QString)));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "StreamFrameReady", this, SLOT(onDbusStreamFrameReady(QString,QString,QString,quint64,quint16,quint16,quint64,double)));
    bus.connect(m_serviceName, kObjectPath, kInterfaceName, "RemoteInputStateChanged", this, SLOT(onDbusRemoteInputStateChanged(QString,QString,bool,qint64,QString)));
}

QDBusInterface DbusClient::makeInterface() const {
    return QDBusInterface(m_serviceName, kObjectPath, kInterfaceName, QDBusConnection::sessionBus());
}

bool DbusClient::isDaemonAvailable() const {
    auto bus = QDBusConnection::sessionBus();
    return bus.isConnected() && bus.interface()->isServiceRegistered(m_serviceName);
}

template <typename T>
static QVector<T> readStructArrayReply(QDBusInterface &iface, const QString &method, QString *errOut, const QList<QVariant> &args = {}) {
    QDBusMessage msg = args.isEmpty() ? iface.call(method) : iface.callWithArgumentList(QDBus::Block, method, args);
    if (msg.type() == QDBusMessage::ErrorMessage) {
        if (errOut) *errOut = msg.errorMessage();
        return {};
    }
    if (msg.arguments().isEmpty()) return {};
    const QVariant &v = msg.arguments().at(0);
    if (v.metaType() == QMetaType::fromType<QDBusArgument>()) {
        QVector<T> list;
        const auto arg = qvariant_cast<QDBusArgument>(v);
        arg.beginArray();
        while (!arg.atEnd()) {
            T item;
            arg >> item;
            list.append(item);
        }
        arg.endArray();
        return list;
    }
    return qdbus_cast<QVector<T>>(v);
}

bool DbusClient::getConnectionStatus(ConnectionStatus &out, QString *errOut) {
    auto iface = makeInterface();
    QDBusMessage msg = iface.call(QStringLiteral("GetConnectionStatus"));
    if (msg.type() == QDBusMessage::ErrorMessage) {
        if (errOut) *errOut = msg.errorMessage();
        return false;
    }
    const auto args = msg.arguments();
    if (args.size() >= 9) {
        out.deviceId = args[0].toString();
        out.deviceName = args[1].toString();
        out.certFingerprint = args[2].toString();
        out.tcpPort = args[3].value<quint16>();
        out.udpPort = args[4].value<quint16>();
        out.totalKnownDevices = args[5].toUInt();
        out.pairedDevices = args[6].toUInt();
        out.connectedDevices = args[7].toUInt();
        out.enabledPlugins = args[8].toStringList();
        return true;
    }
    if (args.size() == 1 && args[0].metaType() == QMetaType::fromType<QDBusArgument>()) {
        const auto arg = qvariant_cast<QDBusArgument>(args[0]);
        arg >> out;
        return true;
    }
    if (errOut) *errOut = QStringLiteral("Unexpected GetConnectionStatus reply shape");
    return false;
}

QVector<DeviceInfo> DbusClient::getDevices(QString *errOut) {
    auto iface = makeInterface();
    return readStructArrayReply<DeviceInfo>(iface, QStringLiteral("GetDevices"), errOut);
}

QVector<PluginStatus> DbusClient::listPlugins(QString *errOut) {
    auto iface = makeInterface();
    return readStructArrayReply<PluginStatus>(iface, QStringLiteral("ListPlugins"), errOut);
}

bool DbusClient::setPluginEnabled(const QString &name, bool enabled, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call(enabled ? "EnablePlugin" : "DisablePlugin", name);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

bool DbusClient::discoverDevices(QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("DiscoverDevices");
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

QString DbusClient::createPairingQr(QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<QString> reply = iface.call("CreatePairingQr");
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return {};
    }
    return reply.value();
}

QString DbusClient::pairWithQr(const QString &qrUri, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<QString> reply = iface.call("PairWithQr", qrUri);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return {};
    }
    return reply.value();
}

QString DbusClient::pairDevice(const QString &deviceId, const QString &code, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<QString> reply = iface.call("PairDevice", deviceId, code);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return {};
    }
    return reply.value();
}

bool DbusClient::unpairDevice(const QString &deviceId, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("UnpairDevice", deviceId);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

bool DbusClient::connectDevice(const QString &deviceId, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("ConnectDevice", deviceId);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

bool DbusClient::disconnectDevice(const QString &deviceId, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("DisconnectDevice", deviceId);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

QString DbusClient::pushClipboard(const QString &deviceId, const QString &text, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<QString> reply = iface.call("PushClipboard", deviceId, text);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return {};
    }
    return reply.value();
}

bool DbusClient::requestClipboardSync(const QString &deviceId, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("RequestClipboardSync", deviceId);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

QStringList DbusClient::sendFiles(const QString &deviceId, const QStringList &paths, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<QStringList> reply = iface.call("SendFiles", deviceId, paths);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return {};
    }
    return reply.value();
}

bool DbusClient::pauseTransfer(const QString &transferId, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("PauseTransfer", transferId);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

bool DbusClient::resumeTransfer(const QString &transferId, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("ResumeTransfer", transferId);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

bool DbusClient::cancelTransfer(const QString &transferId, const QString &reason, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("CancelTransfer", transferId, reason);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

QVector<TransferInfo> DbusClient::listTransfers(quint32 limit, QString *errOut) {
    auto iface = makeInterface();
    return readStructArrayReply<TransferInfo>(iface, QStringLiteral("ListTransfers"), errOut, {QVariant::fromValue(limit)});
}

bool DbusClient::dismissNotification(const QString &deviceId, const QString &notificationId, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("DismissNotification", deviceId, notificationId);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

QVector<NotificationInfo> DbusClient::listNotifications(quint32 limit, QString *errOut) {
    auto iface = makeInterface();
    return readStructArrayReply<NotificationInfo>(iface, QStringLiteral("ListNotifications"), errOut, {QVariant::fromValue(limit)});
}

bool DbusClient::requestDeviceStatus(const QString &deviceId, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("RequestDeviceStatus", deviceId);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

QVector<DeviceStatusInfo> DbusClient::listDeviceStatuses(QString *errOut) {
    auto iface = makeInterface();
    return readStructArrayReply<DeviceStatusInfo>(iface, QStringLiteral("ListDeviceStatuses"), errOut);
}

QVector<SyncEventInfo> DbusClient::listSyncEvents(quint32 limit, QString *errOut) {
    auto iface = makeInterface();
    return readStructArrayReply<SyncEventInfo>(iface, QStringLiteral("ListSyncEvents"), errOut, {QVariant::fromValue(limit)});
}

bool DbusClient::getSyncPreferences(const QString &deviceId, SyncPreferencesInfo &out, QString *errOut) {
    auto iface = makeInterface();
    QDBusMessage msg = iface.call(QStringLiteral("GetSyncPreferences"), deviceId);
    if (msg.type() == QDBusMessage::ErrorMessage) {
        if (errOut) *errOut = msg.errorMessage();
        return false;
    }
    const auto args = msg.arguments();
    if (args.size() >= 11) {
        out.deviceId = args[0].toString();
        out.clipboardEnabled = args[1].toBool();
        out.clipboardMaxBytes = args[2].toUInt();
        out.fileTransferEnabled = args[3].toBool();
        out.downloadDir = args[4].toString();
        out.autoAcceptFiles = args[5].toBool();
        out.notificationsEnabled = args[6].toBool();
        out.notificationShowBody = args[7].toBool();
        out.notificationSyncDismiss = args[8].toBool();
        out.blockedPackages = args[9].toStringList();
        out.deviceStatusEnabled = args[10].toBool();
        return true;
    }
    if (args.size() == 1 && args[0].metaType() == QMetaType::fromType<QDBusArgument>()) {
        const auto arg = qvariant_cast<QDBusArgument>(args[0]);
        arg >> out;
        return true;
    }
    if (errOut) *errOut = QStringLiteral("Unexpected GetSyncPreferences reply shape");
    return false;
}

bool DbusClient::setSyncPreferences(const SyncPreferencesInfo &prefs, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("SetSyncPreferences", QVariant::fromValue(prefs));
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

bool DbusClient::getMediaState(const QString &deviceId, MediaStateInfo &out, QString *errOut) {
    auto iface = makeInterface();
    QDBusMessage msg = iface.call(QStringLiteral("GetMediaState"), deviceId);
    if (msg.type() == QDBusMessage::ErrorMessage) {
        if (errOut) *errOut = msg.errorMessage();
        return false;
    }
    const auto args = msg.arguments();
    if (args.size() >= 13) {
        out.deviceId = args[0].toString();
        out.supported = args[1].toBool();
        out.playerName = args[2].toString();
        out.title = args[3].toString();
        out.artist = args[4].toString();
        out.album = args[5].toString();
        out.playbackState = args[6].toString();
        out.positionMs = args[7].toULongLong();
        out.durationMs = args[8].toULongLong();
        out.canPlay = args[9].toBool();
        out.canPause = args[10].toBool();
        out.canNext = args[11].toBool();
        out.canPrevious = args[12].toBool();
        return true;
    }
    return false;
}

bool DbusClient::sendMediaControl(const QString &deviceId, const QString &action, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("SendMediaControl", deviceId, action);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

bool DbusClient::requestMediaState(const QString &deviceId, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("RequestMediaState", deviceId);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

bool DbusClient::getMediaVolumeState(const QString &deviceId, MediaVolumeInfo &out, QString *errOut) {
    auto iface = makeInterface();
    QDBusMessage msg = iface.call(QStringLiteral("GetMediaVolumeState"), deviceId);
    if (msg.type() == QDBusMessage::ErrorMessage) {
        if (errOut) *errOut = msg.errorMessage();
        return false;
    }
    const auto args = msg.arguments();
    if (args.size() >= 2) {
        out.canAdjustVolume = args[0].toBool();
        out.volumePercent = args[1].toInt();
        return true;
    }
    return false;
}

bool DbusClient::sendMediaVolume(const QString &deviceId, const QString &action, qint32 value, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("SendMediaVolume", deviceId, action, value);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

bool DbusClient::renameDevice(const QString &deviceId, const QString &newName, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("RenameDevice", deviceId, newName);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

bool DbusClient::getClipboardHistoryEnabled(bool &out, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<bool> reply = iface.call("GetClipboardHistoryEnabled");
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    out = reply.value();
    return true;
}

bool DbusClient::setClipboardHistoryEnabled(bool enabled, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("SetClipboardHistoryEnabled", enabled);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

QVector<ClipboardHistoryItemInfo> DbusClient::listClipboardHistory(QString *errOut) {
    auto iface = makeInterface();
    return readStructArrayReply<ClipboardHistoryItemInfo>(iface, QStringLiteral("ListClipboardHistory"), errOut);
}

bool DbusClient::clearClipboardHistory(QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("ClearClipboardHistory");
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

QString DbusClient::shareUrl(const QString &deviceId, const QString &url, const QString &title, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<QString> reply = iface.call("ShareUrl", deviceId, url, title);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return {};
    }
    return reply.value();
}

QVector<SharedUrlInfo> DbusClient::listSharedUrls(quint32 limit, QString *errOut) {
    auto iface = makeInterface();
    return readStructArrayReply<SharedUrlInfo>(iface, QStringLiteral("ListSharedUrls"), errOut, {QVariant::fromValue(limit)});
}

QVector<TelephonyEventInfo> DbusClient::listTelephonyEvents(quint32 limit, QString *errOut) {
    auto iface = makeInterface();
    return readStructArrayReply<TelephonyEventInfo>(iface, QStringLiteral("ListTelephonyEvents"), errOut, {QVariant::fromValue(limit)});
}

QString DbusClient::startCameraStream(const QString &deviceId, const QString &facing, quint16 width, quint16 height, quint8 fps, quint8 quality, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<QString> reply = iface.call("StartCameraStream", deviceId, facing,
        QVariant::fromValue(width), QVariant::fromValue(height),
        QVariant::fromValue(fps), QVariant::fromValue(quality));
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return {};
    }
    return reply.value();
}

bool DbusClient::stopCameraStream(const QString &deviceId, const QString &streamId, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("StopCameraStream", deviceId, streamId);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

QString DbusClient::startScreenMirror(const QString &deviceId, quint16 width, quint16 height, quint8 fps, quint8 quality, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<QString> reply = iface.call("StartScreenMirror", deviceId,
        QVariant::fromValue(width), QVariant::fromValue(height),
        QVariant::fromValue(fps), QVariant::fromValue(quality));
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return {};
    }
    return reply.value();
}

bool DbusClient::stopScreenMirror(const QString &deviceId, const QString &streamId, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("StopScreenMirror", deviceId, streamId);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

QVector<StreamingSessionInfo> DbusClient::listStreamingSessions(QString *errOut) {
    auto iface = makeInterface();
    return readStructArrayReply<StreamingSessionInfo>(iface, QStringLiteral("ListStreamingSessions"), errOut);
}

bool DbusClient::getLatestStreamFrame(const QString &streamId, StreamFrameInfo &out, QString *errOut) {
    auto iface = makeInterface();
    QDBusMessage msg = iface.call(QStringLiteral("GetLatestStreamFrame"), streamId);
    if (msg.type() == QDBusMessage::ErrorMessage) {
        if (errOut) *errOut = msg.errorMessage();
        return false;
    }
    const auto args = msg.arguments();
    if (args.size() >= 6) {
        out.seq = args[0].toULongLong();
        out.width = args[1].value<quint16>();
        out.height = args[2].value<quint16>();
        out.latencyMs = args[3].toULongLong();
        out.measuredFps = args[4].toDouble();
        out.jpegBytes = args[5].toByteArray();
        return true;
    }
    return false;
}

bool DbusClient::probeVirtualCamera(CameraProbeInfo &out, QString *errOut) {
    auto iface = makeInterface();
    QDBusMessage msg = iface.call(QStringLiteral("ProbeVirtualCamera"));
    if (msg.type() == QDBusMessage::ErrorMessage) {
        if (errOut) *errOut = msg.errorMessage();
        return false;
    }
    const auto args = msg.arguments();
    if (args.size() >= 2) {
        out.pipewireAvailable = args[0].toBool();
        out.v4l2Devices = args[1].toStringList();
        return true;
    }
    return false;
}

QString DbusClient::requestRemoteInput(const QString &deviceId, const QString &reason, quint64 ttlSecs, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<QString> reply = iface.call("RequestRemoteInput", deviceId, reason, QVariant::fromValue(ttlSecs));
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return {};
    }
    return reply.value();
}

bool DbusClient::sendRemoteInput(const QString &deviceId, const QString &sessionId, const QString &kind, double xNorm, double yNorm, double dx, double dy, const QString &text, const QString &keyCode, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("SendRemoteInput", deviceId, sessionId, kind, xNorm, yNorm, dx, dy, text, keyCode);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

bool DbusClient::stopRemoteInput(const QString &deviceId, const QString &sessionId, const QString &reason, QString *errOut) {
    auto iface = makeInterface();
    QDBusReply<void> reply = iface.call("StopRemoteInput", deviceId, sessionId, reason);
    if (!reply.isValid()) {
        if (errOut) *errOut = reply.error().message();
        return false;
    }
    return true;
}

bool DbusClient::getRemoteInputState(const QString &deviceId, RemoteInputStateInfo &out, QString *errOut) {
    auto iface = makeInterface();
    QDBusMessage msg = iface.call(QStringLiteral("GetRemoteInputState"), deviceId);
    if (msg.type() == QDBusMessage::ErrorMessage) {
        if (errOut) *errOut = msg.errorMessage();
        return false;
    }
    const auto args = msg.arguments();
    if (args.size() >= 5) {
        out.sessionId = args[0].toString();
        out.deviceId = args[1].toString();
        out.active = args[2].toBool();
        out.expiresAtUnix = args[3].toLongLong();
        out.reason = args[4].toString();
        return true;
    }
    return false;
}

void DbusClient::onDbusDeviceChanged() { emit daemonStateChanged(); }
void DbusClient::onDbusClipboardUpdated(const QString &d, const QString &e, const QString &t, const QString &h, const QString &o) {
    emit clipboardUpdated(d, e, t, h, o);
}
void DbusClient::onDbusTransferStarted(const QString &t, const QString &d, const QString &f, quint64 total) {
    emit transferStarted(t, d, f, total);
}
void DbusClient::onDbusTransferProgress(const QString &t, const QString &d, quint64 b, quint64 total, const QString &st) {
    emit transferProgress(t, d, b, total, st);
}
void DbusClient::onDbusTransferCompleted(const QString &t, const QString &d, bool ok) {
    emit transferCompleted(t, d, ok);
}
void DbusClient::onDbusNotificationReceived(const QString &d, const QString &n, const QString &a, const QString &p, const QString &ti, const QString &b, qint64 posted, bool red) {
    emit notificationReceived(d, n, a, p, ti, b, posted, red);
}
void DbusClient::onDbusNotificationDismissed(const QString &d, const QString &n, const QString &r) {
    emit notificationDismissed(d, n, r);
}
void DbusClient::onDbusDeviceStatusUpdated(const QString &d, bool on, qint32 batt, bool chg, const QString &mod, qint64 sync, bool wifi, qint32 sig) {
    emit deviceStatusUpdated(d, on, batt, chg, mod, sync, wifi, sig);
}
void DbusClient::onDbusMediaStateUpdated(const QString &d, bool sup, const QString &pl, const QString &ti, const QString &ar, const QString &al, const QString &st, quint64 pos, quint64 dur, bool cPlay, bool cPause, bool cNext, bool cPrev) {
    MediaStateInfo info;
    info.deviceId = d;
    info.supported = sup;
    info.playerName = pl;
    info.title = ti;
    info.artist = ar;
    info.album = al;
    info.playbackState = st;
    info.positionMs = pos;
    info.durationMs = dur;
    info.canPlay = cPlay;
    info.canPause = cPause;
    info.canNext = cNext;
    info.canPrevious = cPrev;
    emit mediaStateUpdated(info);
}

void DbusClient::onDbusUrlReceived(const QString &d, const QString &e, const QString &u, const QString &t, bool confirm) {
    emit urlReceived(d, e, u, t, confirm);
}
void DbusClient::onDbusTelephonyEventReceived(const QString &d, const QString &e, const QString &k, const QString &t, const QString &b, bool red, qint64 ts) {
    emit telephonyEventReceived(d, e, k, t, b, red, ts);
}
void DbusClient::onDbusStreamingStarted(const QString &sid, const QString &d, const QString &k, quint16 w, quint16 h, quint8 fps) {
    emit streamingStarted(sid, d, k, w, h, fps);
}
void DbusClient::onDbusStreamingStopped(const QString &sid, const QString &d, const QString &k, const QString &r) {
    emit streamingStopped(sid, d, k, r);
}
void DbusClient::onDbusStreamFrameReady(const QString &sid, const QString &d, const QString &k, quint64 seq, quint16 w, quint16 h, quint64 lat, double fps) {
    emit streamFrameReady(sid, d, k, seq, w, h, lat, fps);
}
void DbusClient::onDbusRemoteInputStateChanged(const QString &sid, const QString &d, bool act, qint64 exp, const QString &r) {
    emit remoteInputStateChanged(sid, d, act, exp, r);
}

} // namespace connect404
