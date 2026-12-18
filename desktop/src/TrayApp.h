#pragma once

#include "DbusClient.h"

#include <QAction>
#include <QDBusServiceWatcher>
#include <QIcon>
#include <QMenu>
#include <QObject>
#include <QSystemTrayIcon>

namespace connect404 {

class TrayController : public QObject {
    Q_OBJECT
public:
    explicit TrayController(
        DbusClient *client,
        bool createSystemTray = true,
        QObject *parent = nullptr);

    QMenu *menu() const { return m_menu; }
    QString statusTooltip() const { return m_tooltip; }

public slots:
    void rebuildMenu();

private slots:
    void onTrayActivated(QSystemTrayIcon::ActivationReason reason);
    void onOpenSettings();
    void onSendFilesToDevice(const QString &deviceId);
    void onToggleClipboardPlugin(bool checked);
    void onPushCurrentClipboard();

private:
    QIcon buildStatusIcon(bool daemonUp, bool anyConnected) const;

    DbusClient *m_client = nullptr;
    QSystemTrayIcon *m_tray = nullptr;
    QMenu *m_menu = nullptr;
    QDBusServiceWatcher *m_watcher = nullptr;
    QString m_tooltip;
    QString m_primaryConnectedDeviceId;
};

} // namespace connect404
