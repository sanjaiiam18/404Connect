/****************************************************************************
** Meta object code from reading C++ file 'DbusClient.h'
**
** Created by: The Qt Meta Object Compiler version 69 (Qt 6.11.2)
**
** WARNING! All changes made in this file will be lost!
*****************************************************************************/

#include "../../../src/DbusClient.h"
#include <QtCore/qmetatype.h>

#include <QtCore/qtmochelpers.h>

#include <memory>


#include <QtCore/qxptype_traits.h>
#if !defined(Q_MOC_OUTPUT_REVISION)
#error "The header file 'DbusClient.h' doesn't include <QObject>."
#elif Q_MOC_OUTPUT_REVISION != 69
#error "This file was generated using the moc from 6.11.2. It"
#error "cannot be used with the include files from this version of Qt."
#error "(The moc has changed too much.)"
#endif

#ifndef Q_CONSTINIT
#define Q_CONSTINIT
#endif

QT_WARNING_PUSH
QT_WARNING_DISABLE_DEPRECATED
QT_WARNING_DISABLE_GCC("-Wuseless-cast")
namespace {
struct qt_meta_tag_ZN10connect40410DbusClientE_t {};
} // unnamed namespace

template <> constexpr inline auto connect404::DbusClient::qt_create_metaobjectdata<qt_meta_tag_ZN10connect40410DbusClientE_t>()
{
    namespace QMC = QtMocConstants;
    QtMocHelpers::StringRefStorage qt_stringData {
        "connect404::DbusClient",
        "daemonStateChanged",
        "",
        "clipboardUpdated",
        "deviceId",
        "eventId",
        "text",
        "hash",
        "origin",
        "transferStarted",
        "transferId",
        "fileName",
        "totalBytes",
        "transferProgress",
        "bytesTransferred",
        "state",
        "transferCompleted",
        "success",
        "notificationReceived",
        "notificationId",
        "appName",
        "packageName",
        "title",
        "body",
        "postedAt",
        "redacted",
        "notificationDismissed",
        "reason",
        "deviceStatusUpdated",
        "online",
        "batteryPercent",
        "charging",
        "model",
        "lastSyncUnix",
        "wifiConnected",
        "signalDbm",
        "mediaStateUpdated",
        "MediaStateInfo",
        "urlReceived",
        "url",
        "requireConfirmation",
        "telephonyEventReceived",
        "kind",
        "privacyRedacted",
        "timestampUnix",
        "streamingStarted",
        "streamId",
        "width",
        "height",
        "fps",
        "streamingStopped",
        "streamFrameReady",
        "seq",
        "latencyMs",
        "measuredFps",
        "remoteInputStateChanged",
        "sessionId",
        "active",
        "expiresAtUnix",
        "onDbusDeviceChanged",
        "onDbusClipboardUpdated",
        "onDbusTransferStarted",
        "onDbusTransferProgress",
        "onDbusTransferCompleted",
        "onDbusNotificationReceived",
        "onDbusNotificationDismissed",
        "onDbusDeviceStatusUpdated",
        "onDbusMediaStateUpdated",
        "supported",
        "playerName",
        "artist",
        "album",
        "playbackState",
        "positionMs",
        "durationMs",
        "canPlay",
        "canPause",
        "canNext",
        "canPrevious",
        "onDbusUrlReceived",
        "onDbusTelephonyEventReceived",
        "onDbusStreamingStarted",
        "onDbusStreamingStopped",
        "onDbusStreamFrameReady",
        "onDbusRemoteInputStateChanged"
    };

    QtMocHelpers::UintData qt_methods {
        // Signal 'daemonStateChanged'
        QtMocHelpers::SignalData<void()>(1, 2, QMC::AccessPublic, QMetaType::Void),
        // Signal 'clipboardUpdated'
        QtMocHelpers::SignalData<void(const QString &, const QString &, const QString &, const QString &, const QString &)>(3, 2, QMC::AccessPublic, QMetaType::Void, {{
            { QMetaType::QString, 4 }, { QMetaType::QString, 5 }, { QMetaType::QString, 6 }, { QMetaType::QString, 7 },
            { QMetaType::QString, 8 },
        }}),
        // Signal 'transferStarted'
        QtMocHelpers::SignalData<void(const QString &, const QString &, const QString &, quint64)>(9, 2, QMC::AccessPublic, QMetaType::Void, {{
            { QMetaType::QString, 10 }, { QMetaType::QString, 4 }, { QMetaType::QString, 11 }, { QMetaType::ULongLong, 12 },
        }}),
        // Signal 'transferProgress'
        QtMocHelpers::SignalData<void(const QString &, const QString &, quint64, quint64, const QString &)>(13, 2, QMC::AccessPublic, QMetaType::Void, {{
            { QMetaType::QString, 10 }, { QMetaType::QString, 4 }, { QMetaType::ULongLong, 14 }, { QMetaType::ULongLong, 12 },
            { QMetaType::QString, 15 },
        }}),
        // Signal 'transferCompleted'
        QtMocHelpers::SignalData<void(const QString &, const QString &, bool)>(16, 2, QMC::AccessPublic, QMetaType::Void, {{
            { QMetaType::QString, 10 }, { QMetaType::QString, 4 }, { QMetaType::Bool, 17 },
        }}),
        // Signal 'notificationReceived'
        QtMocHelpers::SignalData<void(const QString &, const QString &, const QString &, const QString &, const QString &, const QString &, qint64, bool)>(18, 2, QMC::AccessPublic, QMetaType::Void, {{
            { QMetaType::QString, 4 }, { QMetaType::QString, 19 }, { QMetaType::QString, 20 }, { QMetaType::QString, 21 },
            { QMetaType::QString, 22 }, { QMetaType::QString, 23 }, { QMetaType::LongLong, 24 }, { QMetaType::Bool, 25 },
        }}),
        // Signal 'notificationDismissed'
        QtMocHelpers::SignalData<void(const QString &, const QString &, const QString &)>(26, 2, QMC::AccessPublic, QMetaType::Void, {{
            { QMetaType::QString, 4 }, { QMetaType::QString, 19 }, { QMetaType::QString, 27 },
        }}),
        // Signal 'deviceStatusUpdated'
        QtMocHelpers::SignalData<void(const QString &, bool, qint32, bool, const QString &, qint64, bool, qint32)>(28, 2, QMC::AccessPublic, QMetaType::Void, {{
            { QMetaType::QString, 4 }, { QMetaType::Bool, 29 }, { QMetaType::Int, 30 }, { QMetaType::Bool, 31 },
            { QMetaType::QString, 32 }, { QMetaType::LongLong, 33 }, { QMetaType::Bool, 34 }, { QMetaType::Int, 35 },
        }}),
        // Signal 'mediaStateUpdated'
        QtMocHelpers::SignalData<void(const MediaStateInfo &)>(36, 2, QMC::AccessPublic, QMetaType::Void, {{
            { 0x80000000 | 37, 15 },
        }}),
        // Signal 'urlReceived'
        QtMocHelpers::SignalData<void(const QString &, const QString &, const QString &, const QString &, bool)>(38, 2, QMC::AccessPublic, QMetaType::Void, {{
            { QMetaType::QString, 4 }, { QMetaType::QString, 5 }, { QMetaType::QString, 39 }, { QMetaType::QString, 22 },
            { QMetaType::Bool, 40 },
        }}),
        // Signal 'telephonyEventReceived'
        QtMocHelpers::SignalData<void(const QString &, const QString &, const QString &, const QString &, const QString &, bool, qint64)>(41, 2, QMC::AccessPublic, QMetaType::Void, {{
            { QMetaType::QString, 4 }, { QMetaType::QString, 5 }, { QMetaType::QString, 42 }, { QMetaType::QString, 22 },
            { QMetaType::QString, 23 }, { QMetaType::Bool, 43 }, { QMetaType::LongLong, 44 },
        }}),
        // Signal 'streamingStarted'
        QtMocHelpers::SignalData<void(const QString &, const QString &, const QString &, quint16, quint16, quint8)>(45, 2, QMC::AccessPublic, QMetaType::Void, {{
            { QMetaType::QString, 46 }, { QMetaType::QString, 4 }, { QMetaType::QString, 42 }, { QMetaType::UShort, 47 },
            { QMetaType::UShort, 48 }, { QMetaType::UChar, 49 },
        }}),
        // Signal 'streamingStopped'
        QtMocHelpers::SignalData<void(const QString &, const QString &, const QString &, const QString &)>(50, 2, QMC::AccessPublic, QMetaType::Void, {{
            { QMetaType::QString, 46 }, { QMetaType::QString, 4 }, { QMetaType::QString, 42 }, { QMetaType::QString, 27 },
        }}),
        // Signal 'streamFrameReady'
        QtMocHelpers::SignalData<void(const QString &, const QString &, const QString &, quint64, quint16, quint16, quint64, double)>(51, 2, QMC::AccessPublic, QMetaType::Void, {{
            { QMetaType::QString, 46 }, { QMetaType::QString, 4 }, { QMetaType::QString, 42 }, { QMetaType::ULongLong, 52 },
            { QMetaType::UShort, 47 }, { QMetaType::UShort, 48 }, { QMetaType::ULongLong, 53 }, { QMetaType::Double, 54 },
        }}),
        // Signal 'remoteInputStateChanged'
        QtMocHelpers::SignalData<void(const QString &, const QString &, bool, qint64, const QString &)>(55, 2, QMC::AccessPublic, QMetaType::Void, {{
            { QMetaType::QString, 56 }, { QMetaType::QString, 4 }, { QMetaType::Bool, 57 }, { QMetaType::LongLong, 58 },
            { QMetaType::QString, 27 },
        }}),
        // Slot 'onDbusDeviceChanged'
        QtMocHelpers::SlotData<void()>(59, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onDbusClipboardUpdated'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &, const QString &, const QString &)>(60, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 4 }, { QMetaType::QString, 5 }, { QMetaType::QString, 6 }, { QMetaType::QString, 7 },
            { QMetaType::QString, 8 },
        }}),
        // Slot 'onDbusTransferStarted'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &, quint64)>(61, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 10 }, { QMetaType::QString, 4 }, { QMetaType::QString, 11 }, { QMetaType::ULongLong, 12 },
        }}),
        // Slot 'onDbusTransferProgress'
        QtMocHelpers::SlotData<void(const QString &, const QString &, quint64, quint64, const QString &)>(62, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 10 }, { QMetaType::QString, 4 }, { QMetaType::ULongLong, 14 }, { QMetaType::ULongLong, 12 },
            { QMetaType::QString, 15 },
        }}),
        // Slot 'onDbusTransferCompleted'
        QtMocHelpers::SlotData<void(const QString &, const QString &, bool)>(63, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 10 }, { QMetaType::QString, 4 }, { QMetaType::Bool, 17 },
        }}),
        // Slot 'onDbusNotificationReceived'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &, const QString &, const QString &, const QString &, qint64, bool)>(64, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 4 }, { QMetaType::QString, 19 }, { QMetaType::QString, 20 }, { QMetaType::QString, 21 },
            { QMetaType::QString, 22 }, { QMetaType::QString, 23 }, { QMetaType::LongLong, 24 }, { QMetaType::Bool, 25 },
        }}),
        // Slot 'onDbusNotificationDismissed'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &)>(65, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 4 }, { QMetaType::QString, 19 }, { QMetaType::QString, 27 },
        }}),
        // Slot 'onDbusDeviceStatusUpdated'
        QtMocHelpers::SlotData<void(const QString &, bool, qint32, bool, const QString &, qint64, bool, qint32)>(66, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 4 }, { QMetaType::Bool, 29 }, { QMetaType::Int, 30 }, { QMetaType::Bool, 31 },
            { QMetaType::QString, 32 }, { QMetaType::LongLong, 33 }, { QMetaType::Bool, 34 }, { QMetaType::Int, 35 },
        }}),
        // Slot 'onDbusMediaStateUpdated'
        QtMocHelpers::SlotData<void(const QString &, bool, const QString &, const QString &, const QString &, const QString &, const QString &, quint64, quint64, bool, bool, bool, bool)>(67, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 4 }, { QMetaType::Bool, 68 }, { QMetaType::QString, 69 }, { QMetaType::QString, 22 },
            { QMetaType::QString, 70 }, { QMetaType::QString, 71 }, { QMetaType::QString, 72 }, { QMetaType::ULongLong, 73 },
            { QMetaType::ULongLong, 74 }, { QMetaType::Bool, 75 }, { QMetaType::Bool, 76 }, { QMetaType::Bool, 77 },
            { QMetaType::Bool, 78 },
        }}),
        // Slot 'onDbusUrlReceived'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &, const QString &, bool)>(79, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 4 }, { QMetaType::QString, 5 }, { QMetaType::QString, 39 }, { QMetaType::QString, 22 },
            { QMetaType::Bool, 40 },
        }}),
        // Slot 'onDbusTelephonyEventReceived'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &, const QString &, const QString &, bool, qint64)>(80, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 4 }, { QMetaType::QString, 5 }, { QMetaType::QString, 42 }, { QMetaType::QString, 22 },
            { QMetaType::QString, 23 }, { QMetaType::Bool, 43 }, { QMetaType::LongLong, 44 },
        }}),
        // Slot 'onDbusStreamingStarted'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &, quint16, quint16, quint8)>(81, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 46 }, { QMetaType::QString, 4 }, { QMetaType::QString, 42 }, { QMetaType::UShort, 47 },
            { QMetaType::UShort, 48 }, { QMetaType::UChar, 49 },
        }}),
        // Slot 'onDbusStreamingStopped'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &, const QString &)>(82, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 46 }, { QMetaType::QString, 4 }, { QMetaType::QString, 42 }, { QMetaType::QString, 27 },
        }}),
        // Slot 'onDbusStreamFrameReady'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &, quint64, quint16, quint16, quint64, double)>(83, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 46 }, { QMetaType::QString, 4 }, { QMetaType::QString, 42 }, { QMetaType::ULongLong, 52 },
            { QMetaType::UShort, 47 }, { QMetaType::UShort, 48 }, { QMetaType::ULongLong, 53 }, { QMetaType::Double, 54 },
        }}),
        // Slot 'onDbusRemoteInputStateChanged'
        QtMocHelpers::SlotData<void(const QString &, const QString &, bool, qint64, const QString &)>(84, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 56 }, { QMetaType::QString, 4 }, { QMetaType::Bool, 57 }, { QMetaType::LongLong, 58 },
            { QMetaType::QString, 27 },
        }}),
    };
    QtMocHelpers::UintData qt_properties {
    };
    QtMocHelpers::UintData qt_enums {
    };
    return QtMocHelpers::metaObjectData<DbusClient, qt_meta_tag_ZN10connect40410DbusClientE_t>(QMC::MetaObjectFlag{}, qt_stringData,
            qt_methods, qt_properties, qt_enums);
}
Q_CONSTINIT const QMetaObject connect404::DbusClient::staticMetaObject = { {
    QMetaObject::SuperData::link<QObject::staticMetaObject>(),
    qt_staticMetaObjectStaticContent<qt_meta_tag_ZN10connect40410DbusClientE_t>.stringdata,
    qt_staticMetaObjectStaticContent<qt_meta_tag_ZN10connect40410DbusClientE_t>.data,
    qt_static_metacall,
    nullptr,
    qt_staticMetaObjectRelocatingContent<qt_meta_tag_ZN10connect40410DbusClientE_t>.metaTypes,
    nullptr
} };

void connect404::DbusClient::qt_static_metacall(QObject *_o, QMetaObject::Call _c, int _id, void **_a)
{
    auto *_t = static_cast<DbusClient *>(_o);
    if (_c == QMetaObject::InvokeMetaMethod) {
        switch (_id) {
        case 0: _t->daemonStateChanged(); break;
        case 1: _t->clipboardUpdated((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5]))); break;
        case 2: _t->transferStarted((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[4]))); break;
        case 3: _t->transferProgress((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5]))); break;
        case 4: _t->transferCompleted((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[3]))); break;
        case 5: _t->notificationReceived((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[6])),(*reinterpret_cast<std::add_pointer_t<qint64>>(_a[7])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[8]))); break;
        case 6: _t->notificationDismissed((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3]))); break;
        case 7: _t->deviceStatusUpdated((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<qint32>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<qint64>>(_a[6])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[7])),(*reinterpret_cast<std::add_pointer_t<qint32>>(_a[8]))); break;
        case 8: _t->mediaStateUpdated((*reinterpret_cast<std::add_pointer_t<MediaStateInfo>>(_a[1]))); break;
        case 9: _t->urlReceived((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[5]))); break;
        case 10: _t->telephonyEventReceived((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[6])),(*reinterpret_cast<std::add_pointer_t<qint64>>(_a[7]))); break;
        case 11: _t->streamingStarted((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<quint16>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<quint16>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<quint8>>(_a[6]))); break;
        case 12: _t->streamingStopped((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4]))); break;
        case 13: _t->streamFrameReady((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<quint16>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<quint16>>(_a[6])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[7])),(*reinterpret_cast<std::add_pointer_t<double>>(_a[8]))); break;
        case 14: _t->remoteInputStateChanged((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<qint64>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5]))); break;
        case 15: _t->onDbusDeviceChanged(); break;
        case 16: _t->onDbusClipboardUpdated((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5]))); break;
        case 17: _t->onDbusTransferStarted((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[4]))); break;
        case 18: _t->onDbusTransferProgress((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5]))); break;
        case 19: _t->onDbusTransferCompleted((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[3]))); break;
        case 20: _t->onDbusNotificationReceived((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[6])),(*reinterpret_cast<std::add_pointer_t<qint64>>(_a[7])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[8]))); break;
        case 21: _t->onDbusNotificationDismissed((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3]))); break;
        case 22: _t->onDbusDeviceStatusUpdated((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<qint32>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<qint64>>(_a[6])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[7])),(*reinterpret_cast<std::add_pointer_t<qint32>>(_a[8]))); break;
        case 23: _t->onDbusMediaStateUpdated((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[6])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[7])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[8])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[9])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[10])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[11])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[12])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[13]))); break;
        case 24: _t->onDbusUrlReceived((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[5]))); break;
        case 25: _t->onDbusTelephonyEventReceived((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[6])),(*reinterpret_cast<std::add_pointer_t<qint64>>(_a[7]))); break;
        case 26: _t->onDbusStreamingStarted((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<quint16>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<quint16>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<quint8>>(_a[6]))); break;
        case 27: _t->onDbusStreamingStopped((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4]))); break;
        case 28: _t->onDbusStreamFrameReady((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<quint16>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<quint16>>(_a[6])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[7])),(*reinterpret_cast<std::add_pointer_t<double>>(_a[8]))); break;
        case 29: _t->onDbusRemoteInputStateChanged((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<qint64>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5]))); break;
        default: ;
        }
    }
    if (_c == QMetaObject::IndexOfMethod) {
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)()>(_a, &DbusClient::daemonStateChanged, 0))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const QString & , const QString & , const QString & , const QString & , const QString & )>(_a, &DbusClient::clipboardUpdated, 1))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const QString & , const QString & , const QString & , quint64 )>(_a, &DbusClient::transferStarted, 2))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const QString & , const QString & , quint64 , quint64 , const QString & )>(_a, &DbusClient::transferProgress, 3))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const QString & , const QString & , bool )>(_a, &DbusClient::transferCompleted, 4))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const QString & , const QString & , const QString & , const QString & , const QString & , const QString & , qint64 , bool )>(_a, &DbusClient::notificationReceived, 5))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const QString & , const QString & , const QString & )>(_a, &DbusClient::notificationDismissed, 6))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const QString & , bool , qint32 , bool , const QString & , qint64 , bool , qint32 )>(_a, &DbusClient::deviceStatusUpdated, 7))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const MediaStateInfo & )>(_a, &DbusClient::mediaStateUpdated, 8))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const QString & , const QString & , const QString & , const QString & , bool )>(_a, &DbusClient::urlReceived, 9))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const QString & , const QString & , const QString & , const QString & , const QString & , bool , qint64 )>(_a, &DbusClient::telephonyEventReceived, 10))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const QString & , const QString & , const QString & , quint16 , quint16 , quint8 )>(_a, &DbusClient::streamingStarted, 11))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const QString & , const QString & , const QString & , const QString & )>(_a, &DbusClient::streamingStopped, 12))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const QString & , const QString & , const QString & , quint64 , quint16 , quint16 , quint64 , double )>(_a, &DbusClient::streamFrameReady, 13))
            return;
        if (QtMocHelpers::indexOfMethod<void (DbusClient::*)(const QString & , const QString & , bool , qint64 , const QString & )>(_a, &DbusClient::remoteInputStateChanged, 14))
            return;
    }
}

const QMetaObject *connect404::DbusClient::metaObject() const
{
    return QObject::d_ptr->metaObject ? QObject::d_ptr->dynamicMetaObject() : &staticMetaObject;
}

void *connect404::DbusClient::qt_metacast(const char *_clname)
{
    if (!_clname) return nullptr;
    if (!strcmp(_clname, qt_staticMetaObjectStaticContent<qt_meta_tag_ZN10connect40410DbusClientE_t>.strings))
        return static_cast<void*>(this);
    return QObject::qt_metacast(_clname);
}

int connect404::DbusClient::qt_metacall(QMetaObject::Call _c, int _id, void **_a)
{
    _id = QObject::qt_metacall(_c, _id, _a);
    if (_id < 0)
        return _id;
    if (_c == QMetaObject::InvokeMetaMethod) {
        if (_id < 30)
            qt_static_metacall(this, _c, _id, _a);
        _id -= 30;
    }
    if (_c == QMetaObject::RegisterMethodArgumentMetaType) {
        if (_id < 30)
            *reinterpret_cast<QMetaType *>(_a[0]) = QMetaType();
        _id -= 30;
    }
    return _id;
}

// SIGNAL 0
void connect404::DbusClient::daemonStateChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 0, nullptr);
}

// SIGNAL 1
void connect404::DbusClient::clipboardUpdated(const QString & _t1, const QString & _t2, const QString & _t3, const QString & _t4, const QString & _t5)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 1, nullptr, _t1, _t2, _t3, _t4, _t5);
}

// SIGNAL 2
void connect404::DbusClient::transferStarted(const QString & _t1, const QString & _t2, const QString & _t3, quint64 _t4)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 2, nullptr, _t1, _t2, _t3, _t4);
}

// SIGNAL 3
void connect404::DbusClient::transferProgress(const QString & _t1, const QString & _t2, quint64 _t3, quint64 _t4, const QString & _t5)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 3, nullptr, _t1, _t2, _t3, _t4, _t5);
}

// SIGNAL 4
void connect404::DbusClient::transferCompleted(const QString & _t1, const QString & _t2, bool _t3)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 4, nullptr, _t1, _t2, _t3);
}

// SIGNAL 5
void connect404::DbusClient::notificationReceived(const QString & _t1, const QString & _t2, const QString & _t3, const QString & _t4, const QString & _t5, const QString & _t6, qint64 _t7, bool _t8)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 5, nullptr, _t1, _t2, _t3, _t4, _t5, _t6, _t7, _t8);
}

// SIGNAL 6
void connect404::DbusClient::notificationDismissed(const QString & _t1, const QString & _t2, const QString & _t3)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 6, nullptr, _t1, _t2, _t3);
}

// SIGNAL 7
void connect404::DbusClient::deviceStatusUpdated(const QString & _t1, bool _t2, qint32 _t3, bool _t4, const QString & _t5, qint64 _t6, bool _t7, qint32 _t8)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 7, nullptr, _t1, _t2, _t3, _t4, _t5, _t6, _t7, _t8);
}

// SIGNAL 8
void connect404::DbusClient::mediaStateUpdated(const MediaStateInfo & _t1)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 8, nullptr, _t1);
}

// SIGNAL 9
void connect404::DbusClient::urlReceived(const QString & _t1, const QString & _t2, const QString & _t3, const QString & _t4, bool _t5)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 9, nullptr, _t1, _t2, _t3, _t4, _t5);
}

// SIGNAL 10
void connect404::DbusClient::telephonyEventReceived(const QString & _t1, const QString & _t2, const QString & _t3, const QString & _t4, const QString & _t5, bool _t6, qint64 _t7)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 10, nullptr, _t1, _t2, _t3, _t4, _t5, _t6, _t7);
}

// SIGNAL 11
void connect404::DbusClient::streamingStarted(const QString & _t1, const QString & _t2, const QString & _t3, quint16 _t4, quint16 _t5, quint8 _t6)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 11, nullptr, _t1, _t2, _t3, _t4, _t5, _t6);
}

// SIGNAL 12
void connect404::DbusClient::streamingStopped(const QString & _t1, const QString & _t2, const QString & _t3, const QString & _t4)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 12, nullptr, _t1, _t2, _t3, _t4);
}

// SIGNAL 13
void connect404::DbusClient::streamFrameReady(const QString & _t1, const QString & _t2, const QString & _t3, quint64 _t4, quint16 _t5, quint16 _t6, quint64 _t7, double _t8)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 13, nullptr, _t1, _t2, _t3, _t4, _t5, _t6, _t7, _t8);
}

// SIGNAL 14
void connect404::DbusClient::remoteInputStateChanged(const QString & _t1, const QString & _t2, bool _t3, qint64 _t4, const QString & _t5)
{
    QMetaObject::activate<void>(this, &staticMetaObject, 14, nullptr, _t1, _t2, _t3, _t4, _t5);
}
QT_WARNING_POP
