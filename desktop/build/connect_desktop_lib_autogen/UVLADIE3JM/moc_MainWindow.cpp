/****************************************************************************
** Meta object code from reading C++ file 'MainWindow.h'
**
** Created by: The Qt Meta Object Compiler version 69 (Qt 6.11.2)
**
** WARNING! All changes made in this file will be lost!
*****************************************************************************/

#include "../../../src/MainWindow.h"
#include <QtGui/qtextcursor.h>
#include <QtCore/qmetatype.h>

#include <QtCore/qtmochelpers.h>

#include <memory>


#include <QtCore/qxptype_traits.h>
#if !defined(Q_MOC_OUTPUT_REVISION)
#error "The header file 'MainWindow.h' doesn't include <QObject>."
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
struct qt_meta_tag_ZN10connect40410MainWindowE_t {};
} // unnamed namespace

template <> constexpr inline auto connect404::MainWindow::qt_create_metaobjectdata<qt_meta_tag_ZN10connect40410MainWindowE_t>()
{
    namespace QMC = QtMocConstants;
    QtMocHelpers::StringRefStorage qt_stringData {
        "connect404::MainWindow",
        "refreshAll",
        "",
        "onLocalClipboardChanged",
        "onRemoteClipboardUpdated",
        "deviceId",
        "eventId",
        "text",
        "hash",
        "origin",
        "onTransferProgress",
        "transferId",
        "bytesTransferred",
        "totalBytes",
        "state",
        "onDeviceStatusUpdated",
        "online",
        "batteryPercent",
        "charging",
        "model",
        "lastSyncUnix",
        "wifiConnected",
        "signalDbm",
        "onMediaStateUpdated",
        "MediaStateInfo",
        "onUrlReceived",
        "url",
        "title",
        "requireConfirmation",
        "onTelephonyReceived",
        "kind",
        "body",
        "redacted",
        "ts",
        "onStreamFrameReady",
        "streamId",
        "seq",
        "width",
        "height",
        "latencyMs",
        "measuredFps",
        "onStreamingStopped",
        "reason",
        "onRemoteInputStateChanged",
        "sessionId",
        "active",
        "expiresAtUnix",
        "onDiscoverClicked",
        "onCreateQrClicked",
        "onPairSelectedClicked",
        "onUnpairSelectedClicked",
        "onConnectSelectedClicked",
        "onDisconnectSelectedClicked",
        "onRenameSelectedClicked",
        "onMediaActionClicked",
        "action",
        "onPushClipboardClicked",
        "onRequestClipboardClicked",
        "onClearClipboardHistoryClicked",
        "onSendFilesClicked",
        "onRetryTransferClicked",
        "onBrowseDownloadDirClicked",
        "onSavePreferencesClicked",
        "onRefreshStatusClicked",
        "onPauseTransferClicked",
        "onResumeTransferClicked",
        "onCancelTransferClicked",
        "onDismissNotificationClicked",
        "onShareUrlClicked",
        "onOpenSelectedUrlClicked",
        "onStartCameraClicked",
        "onStopCameraClicked",
        "onStartMirrorClicked",
        "onStopMirrorClicked",
        "onToggleMirrorFullscreenClicked",
        "onRequestRemoteInputClicked",
        "onStopRemoteInputClicked"
    };

    QtMocHelpers::UintData qt_methods {
        // Slot 'refreshAll'
        QtMocHelpers::SlotData<void()>(1, 2, QMC::AccessPublic, QMetaType::Void),
        // Slot 'onLocalClipboardChanged'
        QtMocHelpers::SlotData<void()>(3, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onRemoteClipboardUpdated'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &, const QString &, const QString &)>(4, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 5 }, { QMetaType::QString, 6 }, { QMetaType::QString, 7 }, { QMetaType::QString, 8 },
            { QMetaType::QString, 9 },
        }}),
        // Slot 'onTransferProgress'
        QtMocHelpers::SlotData<void(const QString &, const QString &, quint64, quint64, const QString &)>(10, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 11 }, { QMetaType::QString, 5 }, { QMetaType::ULongLong, 12 }, { QMetaType::ULongLong, 13 },
            { QMetaType::QString, 14 },
        }}),
        // Slot 'onDeviceStatusUpdated'
        QtMocHelpers::SlotData<void(const QString &, bool, qint32, bool, const QString &, qint64, bool, qint32)>(15, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 5 }, { QMetaType::Bool, 16 }, { QMetaType::Int, 17 }, { QMetaType::Bool, 18 },
            { QMetaType::QString, 19 }, { QMetaType::LongLong, 20 }, { QMetaType::Bool, 21 }, { QMetaType::Int, 22 },
        }}),
        // Slot 'onMediaStateUpdated'
        QtMocHelpers::SlotData<void(const MediaStateInfo &)>(23, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { 0x80000000 | 24, 14 },
        }}),
        // Slot 'onUrlReceived'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &, const QString &, bool)>(25, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 5 }, { QMetaType::QString, 6 }, { QMetaType::QString, 26 }, { QMetaType::QString, 27 },
            { QMetaType::Bool, 28 },
        }}),
        // Slot 'onTelephonyReceived'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &, const QString &, const QString &, bool, qint64)>(29, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 5 }, { QMetaType::QString, 6 }, { QMetaType::QString, 30 }, { QMetaType::QString, 27 },
            { QMetaType::QString, 31 }, { QMetaType::Bool, 32 }, { QMetaType::LongLong, 33 },
        }}),
        // Slot 'onStreamFrameReady'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &, quint64, quint16, quint16, quint64, double)>(34, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 35 }, { QMetaType::QString, 5 }, { QMetaType::QString, 30 }, { QMetaType::ULongLong, 36 },
            { QMetaType::UShort, 37 }, { QMetaType::UShort, 38 }, { QMetaType::ULongLong, 39 }, { QMetaType::Double, 40 },
        }}),
        // Slot 'onStreamingStopped'
        QtMocHelpers::SlotData<void(const QString &, const QString &, const QString &, const QString &)>(41, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 35 }, { QMetaType::QString, 5 }, { QMetaType::QString, 30 }, { QMetaType::QString, 42 },
        }}),
        // Slot 'onRemoteInputStateChanged'
        QtMocHelpers::SlotData<void(const QString &, const QString &, bool, qint64, const QString &)>(43, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 44 }, { QMetaType::QString, 5 }, { QMetaType::Bool, 45 }, { QMetaType::LongLong, 46 },
            { QMetaType::QString, 42 },
        }}),
        // Slot 'onDiscoverClicked'
        QtMocHelpers::SlotData<void()>(47, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onCreateQrClicked'
        QtMocHelpers::SlotData<void()>(48, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onPairSelectedClicked'
        QtMocHelpers::SlotData<void()>(49, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onUnpairSelectedClicked'
        QtMocHelpers::SlotData<void()>(50, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onConnectSelectedClicked'
        QtMocHelpers::SlotData<void()>(51, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onDisconnectSelectedClicked'
        QtMocHelpers::SlotData<void()>(52, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onRenameSelectedClicked'
        QtMocHelpers::SlotData<void()>(53, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onMediaActionClicked'
        QtMocHelpers::SlotData<void(const QString &)>(54, 2, QMC::AccessPrivate, QMetaType::Void, {{
            { QMetaType::QString, 55 },
        }}),
        // Slot 'onPushClipboardClicked'
        QtMocHelpers::SlotData<void()>(56, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onRequestClipboardClicked'
        QtMocHelpers::SlotData<void()>(57, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onClearClipboardHistoryClicked'
        QtMocHelpers::SlotData<void()>(58, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onSendFilesClicked'
        QtMocHelpers::SlotData<void()>(59, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onRetryTransferClicked'
        QtMocHelpers::SlotData<void()>(60, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onBrowseDownloadDirClicked'
        QtMocHelpers::SlotData<void()>(61, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onSavePreferencesClicked'
        QtMocHelpers::SlotData<void()>(62, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onRefreshStatusClicked'
        QtMocHelpers::SlotData<void()>(63, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onPauseTransferClicked'
        QtMocHelpers::SlotData<void()>(64, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onResumeTransferClicked'
        QtMocHelpers::SlotData<void()>(65, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onCancelTransferClicked'
        QtMocHelpers::SlotData<void()>(66, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onDismissNotificationClicked'
        QtMocHelpers::SlotData<void()>(67, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onShareUrlClicked'
        QtMocHelpers::SlotData<void()>(68, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onOpenSelectedUrlClicked'
        QtMocHelpers::SlotData<void()>(69, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onStartCameraClicked'
        QtMocHelpers::SlotData<void()>(70, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onStopCameraClicked'
        QtMocHelpers::SlotData<void()>(71, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onStartMirrorClicked'
        QtMocHelpers::SlotData<void()>(72, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onStopMirrorClicked'
        QtMocHelpers::SlotData<void()>(73, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onToggleMirrorFullscreenClicked'
        QtMocHelpers::SlotData<void()>(74, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onRequestRemoteInputClicked'
        QtMocHelpers::SlotData<void()>(75, 2, QMC::AccessPrivate, QMetaType::Void),
        // Slot 'onStopRemoteInputClicked'
        QtMocHelpers::SlotData<void()>(76, 2, QMC::AccessPrivate, QMetaType::Void),
    };
    QtMocHelpers::UintData qt_properties {
    };
    QtMocHelpers::UintData qt_enums {
    };
    return QtMocHelpers::metaObjectData<MainWindow, qt_meta_tag_ZN10connect40410MainWindowE_t>(QMC::MetaObjectFlag{}, qt_stringData,
            qt_methods, qt_properties, qt_enums);
}
Q_CONSTINIT const QMetaObject connect404::MainWindow::staticMetaObject = { {
    QMetaObject::SuperData::link<QMainWindow::staticMetaObject>(),
    qt_staticMetaObjectStaticContent<qt_meta_tag_ZN10connect40410MainWindowE_t>.stringdata,
    qt_staticMetaObjectStaticContent<qt_meta_tag_ZN10connect40410MainWindowE_t>.data,
    qt_static_metacall,
    nullptr,
    qt_staticMetaObjectRelocatingContent<qt_meta_tag_ZN10connect40410MainWindowE_t>.metaTypes,
    nullptr
} };

void connect404::MainWindow::qt_static_metacall(QObject *_o, QMetaObject::Call _c, int _id, void **_a)
{
    auto *_t = static_cast<MainWindow *>(_o);
    if (_c == QMetaObject::InvokeMetaMethod) {
        switch (_id) {
        case 0: _t->refreshAll(); break;
        case 1: _t->onLocalClipboardChanged(); break;
        case 2: _t->onRemoteClipboardUpdated((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5]))); break;
        case 3: _t->onTransferProgress((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5]))); break;
        case 4: _t->onDeviceStatusUpdated((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<qint32>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<qint64>>(_a[6])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[7])),(*reinterpret_cast<std::add_pointer_t<qint32>>(_a[8]))); break;
        case 5: _t->onMediaStateUpdated((*reinterpret_cast<std::add_pointer_t<MediaStateInfo>>(_a[1]))); break;
        case 6: _t->onUrlReceived((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[5]))); break;
        case 7: _t->onTelephonyReceived((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[6])),(*reinterpret_cast<std::add_pointer_t<qint64>>(_a[7]))); break;
        case 8: _t->onStreamFrameReady((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<quint16>>(_a[5])),(*reinterpret_cast<std::add_pointer_t<quint16>>(_a[6])),(*reinterpret_cast<std::add_pointer_t<quint64>>(_a[7])),(*reinterpret_cast<std::add_pointer_t<double>>(_a[8]))); break;
        case 9: _t->onStreamingStopped((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[4]))); break;
        case 10: _t->onRemoteInputStateChanged((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast<std::add_pointer_t<bool>>(_a[3])),(*reinterpret_cast<std::add_pointer_t<qint64>>(_a[4])),(*reinterpret_cast<std::add_pointer_t<QString>>(_a[5]))); break;
        case 11: _t->onDiscoverClicked(); break;
        case 12: _t->onCreateQrClicked(); break;
        case 13: _t->onPairSelectedClicked(); break;
        case 14: _t->onUnpairSelectedClicked(); break;
        case 15: _t->onConnectSelectedClicked(); break;
        case 16: _t->onDisconnectSelectedClicked(); break;
        case 17: _t->onRenameSelectedClicked(); break;
        case 18: _t->onMediaActionClicked((*reinterpret_cast<std::add_pointer_t<QString>>(_a[1]))); break;
        case 19: _t->onPushClipboardClicked(); break;
        case 20: _t->onRequestClipboardClicked(); break;
        case 21: _t->onClearClipboardHistoryClicked(); break;
        case 22: _t->onSendFilesClicked(); break;
        case 23: _t->onRetryTransferClicked(); break;
        case 24: _t->onBrowseDownloadDirClicked(); break;
        case 25: _t->onSavePreferencesClicked(); break;
        case 26: _t->onRefreshStatusClicked(); break;
        case 27: _t->onPauseTransferClicked(); break;
        case 28: _t->onResumeTransferClicked(); break;
        case 29: _t->onCancelTransferClicked(); break;
        case 30: _t->onDismissNotificationClicked(); break;
        case 31: _t->onShareUrlClicked(); break;
        case 32: _t->onOpenSelectedUrlClicked(); break;
        case 33: _t->onStartCameraClicked(); break;
        case 34: _t->onStopCameraClicked(); break;
        case 35: _t->onStartMirrorClicked(); break;
        case 36: _t->onStopMirrorClicked(); break;
        case 37: _t->onToggleMirrorFullscreenClicked(); break;
        case 38: _t->onRequestRemoteInputClicked(); break;
        case 39: _t->onStopRemoteInputClicked(); break;
        default: ;
        }
    }
}

const QMetaObject *connect404::MainWindow::metaObject() const
{
    return QObject::d_ptr->metaObject ? QObject::d_ptr->dynamicMetaObject() : &staticMetaObject;
}

void *connect404::MainWindow::qt_metacast(const char *_clname)
{
    if (!_clname) return nullptr;
    if (!strcmp(_clname, qt_staticMetaObjectStaticContent<qt_meta_tag_ZN10connect40410MainWindowE_t>.strings))
        return static_cast<void*>(this);
    return QMainWindow::qt_metacast(_clname);
}

int connect404::MainWindow::qt_metacall(QMetaObject::Call _c, int _id, void **_a)
{
    _id = QMainWindow::qt_metacall(_c, _id, _a);
    if (_id < 0)
        return _id;
    if (_c == QMetaObject::InvokeMetaMethod) {
        if (_id < 40)
            qt_static_metacall(this, _c, _id, _a);
        _id -= 40;
    }
    if (_c == QMetaObject::RegisterMethodArgumentMetaType) {
        if (_id < 40)
            *reinterpret_cast<QMetaType *>(_a[0]) = QMetaType();
        _id -= 40;
    }
    return _id;
}
QT_WARNING_POP
