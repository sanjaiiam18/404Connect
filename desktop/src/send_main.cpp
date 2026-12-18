#include "DbusClient.h"
#include "PathValidator.h"

#include <QApplication>
#include <QComboBox>
#include <QCommandLineParser>
#include <QDBusConnection>
#include <QDBusInterface>
#include <QDialog>
#include <QHBoxLayout>
#include <QLabel>
#include <QMessageBox>
#include <QProgressBar>
#include <QPushButton>
#include <QSet>
#include <QVBoxLayout>

static void notifyDesktop(const QString &title, const QString &body) {
    QDBusInterface notif(
        QStringLiteral("org.freedesktop.Notifications"),
        QStringLiteral("/org/freedesktop/Notifications"),
        QStringLiteral("org.freedesktop.Notifications"),
        QDBusConnection::sessionBus());
    if (notif.isValid()) {
        notif.asyncCall(
            QStringLiteral("Notify"),
            QStringLiteral("404 Connect"),
            quint32(0),
            QStringLiteral("smartphone"),
            title,
            body,
            QStringList(),
            QVariantMap(),
            5000);
    }
}

int main(int argc, char *argv[]) {
    QApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("404-connect-send"));
    app.setApplicationVersion(QStringLiteral("0.4.0"));

    QCommandLineParser parser;
    parser.addHelpOption();
    parser.addVersionOption();
    QCommandLineOption busOpt(QStringLiteral("dbus-name"), QStringLiteral("D-Bus service name"), QStringLiteral("name"), QStringLiteral("org._404OS.Connect"));
    QCommandLineOption devOpt(QStringLiteral("device"), QStringLiteral("Target device ID"), QStringLiteral("id"));
    parser.addOption(busOpt);
    parser.addOption(devOpt);
    parser.addPositionalArgument(QStringLiteral("files"), QStringLiteral("Files or folders to send"), QStringLiteral("<files...>"));
    parser.process(app);

    const QStringList rawPaths = parser.positionalArguments();
    if (rawPaths.isEmpty()) {
        QMessageBox::warning(nullptr, QStringLiteral("404 Connect"), QStringLiteral("No files or folders selected to send."));
        return 1;
    }

    const auto validated = connect404::PathValidator::collectValidatedFiles(rawPaths);
    if (validated.validFiles.isEmpty()) {
        QMessageBox::warning(
            nullptr,
            QStringLiteral("404 Connect — Invalid Selection"),
            validated.rejectedReasons.join(QLatin1Char('\n')));
        return 1;
    }

    connect404::DbusClient client(parser.value(busOpt));
    if (!client.isDaemonAvailable()) {
        QMessageBox::critical(
            nullptr,
            QStringLiteral("404 Connect Daemon Offline"),
            QStringLiteral("404-connectd is not running on session D-Bus (%1).").arg(client.serviceName()));
        return 1;
    }

    const auto allDevices = client.getDevices();
    QVector<connect404::DeviceInfo> connectedPaired;
    for (const auto &d : allDevices) {
        if (d.paired && !d.revoked && d.connectionState == QStringLiteral("connected")) {
            connectedPaired.append(d);
        }
    }
    if (connectedPaired.isEmpty()) {
        QMessageBox::information(
            nullptr,
            QStringLiteral("404 Connect"),
            QStringLiteral("No paired Android devices are currently connected."));
        return 1;
    }

    QString targetId = parser.value(devOpt).trimmed();
    QString targetName = targetId;
    if (targetId.isEmpty()) {
        if (connectedPaired.size() == 1) {
            targetId = connectedPaired[0].deviceId;
            targetName = connectedPaired[0].deviceName;
        } else {
            QDialog dlg;
            dlg.setWindowTitle(QStringLiteral("Send to 404 Connect Device"));
            dlg.setStyleSheet(QStringLiteral(
                "QDialog { background-color: #06090F; color: #F1F5F9; }"
                "QComboBox, QPushButton { background-color: #121B28; color: #00E5FF; border: 1px solid #4400E5FF; border-radius: 6px; padding: 8px; }"));
            auto *v = new QVBoxLayout(&dlg);
            v->addWidget(new QLabel(QStringLiteral("Select target device for %1 file(s):").arg(validated.validFiles.size())));
            auto *combo = new QComboBox(&dlg);
            for (const auto &d : connectedPaired) {
                combo->addItem(QStringLiteral("%1 (%2)").arg(d.deviceName, d.deviceType), d.deviceId);
            }
            v->addWidget(combo);
            auto *okBtn = new QPushButton(QStringLiteral("Send Files"), &dlg);
            QObject::connect(okBtn, &QPushButton::clicked, &dlg, &QDialog::accept);
            v->addWidget(okBtn);
            if (dlg.exec() != QDialog::Accepted) return 0;
            targetId = combo->currentData().toString();
            targetName = combo->currentText();
        }
    } else {
        for (const auto &d : connectedPaired) {
            if (d.deviceId == targetId) {
                targetName = d.deviceName;
                break;
            }
        }
    }

    QString err;
    const QStringList txIds = client.sendFiles(targetId, validated.validFiles, &err);
    if (txIds.isEmpty()) {
        notifyDesktop(QStringLiteral("404 Connect Transfer Failed"), err);
        QMessageBox::critical(nullptr, QStringLiteral("Send Failed"), err);
        return 1;
    }

    QDialog progDlg;
    progDlg.setWindowTitle(QStringLiteral("Sending %1 file(s) to %2").arg(txIds.size()).arg(targetName));
    progDlg.resize(460, 170);
    progDlg.setStyleSheet(QStringLiteral(
        "QDialog { background-color: #06090F; color: #F1F5F9; }"
        "QProgressBar { background-color: #121B28; border: 1px solid #334155; border-radius: 6px; text-align: center; color: #F1F5F9; }"
        "QProgressBar::chunk { background-color: #00E5FF; }"
        "QPushButton { background-color: #121B28; color: #EF4444; border: 1px solid #55EF4444; border-radius: 6px; padding: 6px 14px; }"));
    auto *layout = new QVBoxLayout(&progDlg);
    auto *statusLbl = new QLabel(QStringLiteral("Waiting for %1 to accept transfer...").arg(targetName));
    auto *bar = new QProgressBar;
    bar->setRange(0, 100);
    auto *cancelBtn = new QPushButton(QStringLiteral("Cancel All"));
    layout->addWidget(statusLbl);
    layout->addWidget(bar);
    layout->addWidget(cancelBtn);

    QSet<QString> pendingIds(txIds.begin(), txIds.end());
    int succeeded = 0;
    int failed = 0;

    QObject::connect(cancelBtn, &QPushButton::clicked, &progDlg, [&]() {
        for (const QString &id : std::as_const(pendingIds)) {
            client.cancelTransfer(id, QStringLiteral("cancelled from Dolphin"));
        }
        progDlg.reject();
    });

    QObject::connect(&client, &connect404::DbusClient::transferProgress, &progDlg, [&](const QString &tid, const QString &, quint64 done, quint64 total, const QString &st) {
        if (!pendingIds.contains(tid)) return;
        int pct = total > 0 ? static_cast<int>((done * 100) / total) : 0;
        bar->setValue(pct);
        statusLbl->setText(QStringLiteral("Transferring (%1): %2 / %3 bytes").arg(st).arg(done).arg(total));
    });

    QObject::connect(&client, &connect404::DbusClient::transferCompleted, &progDlg, [&](const QString &tid, const QString &, bool ok) {
        if (!pendingIds.remove(tid)) return;
        if (ok) succeeded++;
        else failed++;
        if (pendingIds.isEmpty()) {
            bar->setValue(100);
            if (failed == 0) {
                notifyDesktop(QStringLiteral("404 Connect Transfer Complete"),
                              QStringLiteral("Sent %1 file(s) to %2").arg(succeeded).arg(targetName));
                progDlg.accept();
            } else {
                notifyDesktop(QStringLiteral("404 Connect Transfer Error"),
                              QStringLiteral("%1 succeeded, %2 failed").arg(succeeded).arg(failed));
                progDlg.reject();
            }
        }
    });

    return progDlg.exec() == QDialog::Accepted ? 0 : 1;
}
