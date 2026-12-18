#include "TrayApp.h"

#include <QApplication>
#include <QClipboard>
#include <QCoreApplication>
#include <QDBusConnection>
#include <QFileDialog>
#include <QGuiApplication>
#include <QPainter>
#include <QPixmap>
#include <QProcess>

namespace connect404 {

TrayController::TrayController(DbusClient *client, bool createSystemTray, QObject *parent)
    : QObject(parent), m_client(client) {
    m_menu = new QMenu();

    if (createSystemTray) {
        m_tray = new QSystemTrayIcon(buildStatusIcon(false, false), this);
        m_tray->setContextMenu(m_menu);
        connect(m_tray, &QSystemTrayIcon::activated, this, &TrayController::onTrayActivated);
        m_tray->show();
    }

    m_watcher = new QDBusServiceWatcher(
        m_client->serviceName(),
        QDBusConnection::sessionBus(),
        QDBusServiceWatcher::WatchForRegistration | QDBusServiceWatcher::WatchForUnregistration,
        this);
    connect(m_watcher, &QDBusServiceWatcher::serviceRegistered, this, &TrayController::rebuildMenu);
    connect(m_watcher, &QDBusServiceWatcher::serviceUnregistered, this, &TrayController::rebuildMenu);

    connect(m_client, &DbusClient::daemonStateChanged, this, &TrayController::rebuildMenu);
    connect(m_client, &DbusClient::deviceStatusUpdated, this, &TrayController::rebuildMenu);
    connect(m_client, &DbusClient::mediaStateUpdated, this, &TrayController::rebuildMenu);
    connect(m_client, &DbusClient::transferCompleted, this, &TrayController::rebuildMenu);

    rebuildMenu();
}

QIcon TrayController::buildStatusIcon(bool daemonUp, bool anyConnected) const {
    QPixmap pm(64, 64);
    pm.fill(Qt::transparent);
    QPainter p(&pm);
    p.setRenderHint(QPainter::Antialiasing, true);

    QColor bg(QStringLiteral("#0C121C"));
    QColor ring = !daemonUp
        ? QColor(QStringLiteral("#EF4444"))
        : (anyConnected ? QColor(QStringLiteral("#00E5FF")) : QColor(QStringLiteral("#64748B")));

    p.setBrush(bg);
    p.setPen(QPen(ring, 5));
    p.drawRoundedRect(6, 6, 52, 52, 14, 14);

    p.setPen(ring);
    QFont f = p.font();
    f.setBold(true);
    f.setPixelSize(20);
    p.setFont(f);
    p.drawText(pm.rect(), Qt::AlignCenter, QStringLiteral("404"));

    if (daemonUp && anyConnected) {
        p.setBrush(QColor(QStringLiteral("#10B981")));
        p.setPen(Qt::NoPen);
        p.drawEllipse(44, 44, 14, 14);
    }
    return QIcon(pm);
}

void TrayController::rebuildMenu() {
    m_menu->clear();
    m_primaryConnectedDeviceId.clear();

    if (!m_client->isDaemonAvailable()) {
        m_tooltip = QStringLiteral("404 Connect — Daemon unavailable");
        if (m_tray) {
            m_tray->setIcon(buildStatusIcon(false, false));
            m_tray->setToolTip(m_tooltip);
        }
        auto *offlineAct = m_menu->addAction(QStringLiteral("404-connectd Offline"));
        offlineAct->setEnabled(false);
        m_menu->addSeparator();
        m_menu->addAction(QStringLiteral("Open 404 Connect Settings..."), this, &TrayController::onOpenSettings);
        m_menu->addAction(QStringLiteral("Quit Tray"), qApp, &QCoreApplication::quit);
        return;
    }

    ConnectionStatus status;
    m_client->getConnectionStatus(status);
    const auto devices = m_client->getDevices();
    const auto statuses = m_client->listDeviceStatuses();
    const auto plugins = m_client->listPlugins();

    bool anyConnected = status.connectedDevices > 0;
    m_tooltip = anyConnected
        ? QStringLiteral("404 Connect — %1 connected").arg(status.connectedDevices)
        : QStringLiteral("404 Connect — Disconnected");

    if (m_tray) {
        m_tray->setIcon(buildStatusIcon(true, anyConnected));
        m_tray->setToolTip(m_tooltip);
    }

    auto *headerAct = m_menu->addAction(QStringLiteral("%1 (%2 connected)")
                                            .arg(status.deviceName.isEmpty() ? QStringLiteral("404 Connect") : status.deviceName)
                                            .arg(status.connectedDevices));
    headerAct->setEnabled(false);
    m_menu->addSeparator();

    // Paired Devices & Battery info
    bool anyPaired = false;
    for (const auto &d : devices) {
        if (!d.paired || d.revoked) continue;
        anyPaired = true;
        bool isConn = (d.connectionState == QStringLiteral("connected"));
        if (isConn && m_primaryConnectedDeviceId.isEmpty()) {
            m_primaryConnectedDeviceId = d.deviceId;
        }

        QString battText;
        for (const auto &st : statuses) {
            if (st.deviceId == d.deviceId && st.batteryPercent >= 0) {
                battText = QStringLiteral(" • %1%%2")
                               .arg(st.batteryPercent)
                               .arg(st.charging ? QStringLiteral(" ⚡") : QString());
                break;
            }
        }

        QString title = QStringLiteral("%1 (%2)%3")
                            .arg(d.deviceName, isConn ? QStringLiteral("Connected") : QStringLiteral("Offline"), battText);
        QMenu *devMenu = m_menu->addMenu(title);
        if (isConn) {
            devMenu->addAction(QStringLiteral("Send Files..."), this, [this, id = d.deviceId]() {
                onSendFilesToDevice(id);
            });
            devMenu->addAction(QStringLiteral("Disconnect Device"), this, [this, id = d.deviceId]() {
                m_client->disconnectDevice(id);
                rebuildMenu();
            });
        } else {
            devMenu->addAction(QStringLiteral("Connect Device"), this, [this, id = d.deviceId]() {
                m_client->connectDevice(id);
                rebuildMenu();
            });
        }
    }
    if (!anyPaired) {
        auto *noDev = m_menu->addAction(QStringLiteral("No paired devices"));
        noDev->setEnabled(false);
    }

    // Quick Actions
    m_menu->addSeparator();
    bool clipEnabled = false;
    for (const auto &p : plugins) {
        if (p.name == QStringLiteral("clipboard")) {
            clipEnabled = p.enabled;
            break;
        }
    }
    auto *clipToggle = m_menu->addAction(QStringLiteral("Clipboard Sync Enabled"));
    clipToggle->setCheckable(true);
    clipToggle->setChecked(clipEnabled);
    connect(clipToggle, &QAction::toggled, this, &TrayController::onToggleClipboardPlugin);

    if (anyConnected) {
        m_menu->addAction(QStringLiteral("Sync Current Clipboard Now"), this, &TrayController::onPushCurrentClipboard);
        m_menu->addAction(QStringLiteral("Send File to %1...").arg(m_primaryConnectedDeviceId.left(8)), this, [this]() {
            onSendFilesToDevice(m_primaryConnectedDeviceId);
        });

        // Media Controls (only exposed when Android actually supports media operations)
        MediaStateInfo media;
        if (m_client->getMediaState(m_primaryConnectedDeviceId, media) && media.supported) {
            QMenu *mediaMenu = m_menu->addMenu(QStringLiteral("Media: %1").arg(media.title.isEmpty() ? media.playerName : media.title));
            if (media.canPrevious) {
                mediaMenu->addAction(QStringLiteral("Previous Track"), this, [this, id = m_primaryConnectedDeviceId]() {
                    m_client->sendMediaControl(id, QStringLiteral("previous"));
                });
            }
            if (media.canPlay && media.playbackState != QStringLiteral("playing")) {
                mediaMenu->addAction(QStringLiteral("Play"), this, [this, id = m_primaryConnectedDeviceId]() {
                    m_client->sendMediaControl(id, QStringLiteral("play"));
                });
            }
            if (media.canPause && media.playbackState == QStringLiteral("playing")) {
                mediaMenu->addAction(QStringLiteral("Pause"), this, [this, id = m_primaryConnectedDeviceId]() {
                    m_client->sendMediaControl(id, QStringLiteral("pause"));
                });
            }
            if (media.canNext) {
                mediaMenu->addAction(QStringLiteral("Next Track"), this, [this, id = m_primaryConnectedDeviceId]() {
                    m_client->sendMediaControl(id, QStringLiteral("next"));
                });
            }
        }
    }

    m_menu->addSeparator();
    m_menu->addAction(QStringLiteral("Open 404 Connect Settings..."), this, &TrayController::onOpenSettings);
    m_menu->addAction(QStringLiteral("Quit Tray"), qApp, &QCoreApplication::quit);
}

void TrayController::onTrayActivated(QSystemTrayIcon::ActivationReason reason) {
    if (reason == QSystemTrayIcon::Trigger || reason == QSystemTrayIcon::DoubleClick) {
        onOpenSettings();
    }
}

void TrayController::onOpenSettings() {
    const QString appDir = QCoreApplication::applicationDirPath();
    const QString localUi = appDir + QStringLiteral("/404-connect-ui");
    const QString bin = QFile::exists(localUi) ? localUi : QStringLiteral("404-connect-ui");
    QProcess::startDetached(bin, {QStringLiteral("--dbus-name"), m_client->serviceName()});
}

void TrayController::onSendFilesToDevice(const QString &deviceId) {
    if (deviceId.isEmpty()) return;
    const QStringList files = QFileDialog::getOpenFileNames(nullptr, QStringLiteral("Send Files to Android Device"));
    if (files.isEmpty()) return;
    m_client->sendFiles(deviceId, files);
}

void TrayController::onToggleClipboardPlugin(bool checked) {
    m_client->setPluginEnabled(QStringLiteral("clipboard"), checked);
    rebuildMenu();
}

void TrayController::onPushCurrentClipboard() {
    if (!QGuiApplication::clipboard()) return;
    const QString text = QGuiApplication::clipboard()->text();
    if (!text.isEmpty()) {
        m_client->pushClipboard(m_primaryConnectedDeviceId, text);
    }
}

} // namespace connect404
