#include "DbusClient.h"
#include "MainWindow.h"
#include "PathValidator.h"
#include "QrCode.h"
#include "TrayApp.h"

#include <QDir>
#include <QFile>
#include <QProcess>
#include <QTemporaryDir>
#include <QTest>
#include <QUuid>

class DesktopUiTests : public QObject {
    Q_OBJECT
private slots:
    void navigation_switches_all_ten_pages_and_themes() {
        connect404::DbusClient client(QStringLiteral("org._404OS.Connect.NonExistentTest"));
        connect404::MainWindow win(&client, false);
        QCOMPARE(win.currentPageIndex(), 0);
        for (int i = 0; i < 10; ++i) {
            win.setCurrentPageIndex(i);
            QCOMPARE(win.currentPageIndex(), i);
        }
        QVERIFY(win.isDarkTheme());
        win.setDarkTheme(false);
        QVERIFY(!win.isDarkTheme());
        win.setDarkTheme(true);
        QVERIFY(win.isDarkTheme());
    }

    void tray_handles_unavailable_daemon_gracefully() {
        connect404::DbusClient client(QStringLiteral("org._404OS.Connect.UnavailableTrayTest"));
        connect404::TrayController tray(&client, false);
        QVERIFY(tray.menu() != nullptr);
        QVERIFY(!tray.menu()->actions().isEmpty());
        QVERIFY(tray.statusTooltip().contains(QStringLiteral("Offline"), Qt::CaseInsensitive) ||
                tray.statusTooltip().contains(QStringLiteral("unavailable"), Qt::CaseInsensitive));
    }

    void path_validator_blocks_traversal_and_expands_folders() {
        QTemporaryDir temp;
        QVERIFY(temp.isValid());

        const QString fileA = temp.filePath(QStringLiteral("photo.png"));
        {
            QFile f(fileA);
            QVERIFY(f.open(QIODevice::WriteOnly));
            f.write("pngdata");
        }

        const QString subDirPath = temp.filePath(QStringLiteral("docs"));
        QVERIFY(QDir().mkpath(subDirPath));
        const QString fileB = subDirPath + QStringLiteral("/notes.txt");
        {
            QFile f(fileB);
            QVERIFY(f.open(QIODevice::WriteOnly));
            f.write("hello");
        }

        const QString traversal = temp.path() + QStringLiteral("/../etc/passwd");
        const QString missing = temp.filePath(QStringLiteral("does-not-exist.bin"));

        const auto res = connect404::PathValidator::collectValidatedFiles({
            fileA,
            subDirPath,
            traversal,
            missing,
        });

        QCOMPARE(res.validFiles.size(), 2);
        QCOMPARE(res.rejectedReasons.size(), 2);
        QVERIFY(res.validFiles.contains(QFileInfo(fileA).canonicalFilePath()));
        QVERIFY(res.validFiles.contains(QFileInfo(fileB).canonicalFilePath()));
    }

    void dbus_client_interacts_with_real_daemon_and_handles_stop() {
        const QString daemonBin = QString::fromLocal8Bit(qgetenv("CONNECTD_BIN_PATH"));
        if (daemonBin.isEmpty() || !QFile::exists(daemonBin)) {
            QSKIP("CONNECTD_BIN_PATH not set; skipping live daemon D-Bus C++ test");
        }
        if (qEnvironmentVariableIsEmpty("DBUS_SESSION_BUS_ADDRESS")) {
            QSKIP("DBUS_SESSION_BUS_ADDRESS not set");
        }

        QTemporaryDir dataDir;
        QVERIFY(dataDir.isValid());
        const QString suffix = QUuid::createUuid().toString(QUuid::Id128).left(12);
        const QString busName = QStringLiteral("org._404OS.Connect.QtTest_%1").arg(suffix);

        QProcess proc;
        proc.start(daemonBin, {
            QStringLiteral("--test-mode"),
            QStringLiteral("--data-root"), dataDir.path(),
            QStringLiteral("--device-name"), QStringLiteral("qt-phase4-host"),
            QStringLiteral("--tcp-port"), QStringLiteral("0"),
            QStringLiteral("--udp-port"), QStringLiteral("0"),
            QStringLiteral("--dbus-name"), busName,
        });
        QVERIFY(proc.waitForStarted(3000));

        connect404::DbusClient client(busName);
        QTRY_VERIFY_WITH_TIMEOUT(client.isDaemonAvailable(), 5000);

        connect404::ConnectionStatus st;
        QString err;
        QVERIFY2(client.getConnectionStatus(st, &err), qPrintable(err));
        QCOMPARE(st.deviceName, QStringLiteral("qt-phase4-host"));

        QVERIFY(client.setPluginEnabled(QStringLiteral("media"), false, &err));
        QVERIFY(client.setPluginEnabled(QStringLiteral("media"), true, &err));

        connect404::MediaStateInfo media;
        QVERIFY(client.getMediaState(QStringLiteral("missing-phone"), media, &err));
        QVERIFY(!media.supported);

        QVERIFY(!client.disconnectDevice(QStringLiteral("missing-phone"), &err));
        QVERIFY(!err.isEmpty());

        connect404::CameraProbeInfo probe;
        QVERIFY(client.probeVirtualCamera(probe, &err));

        bool histEn = true;
        QVERIFY(client.getClipboardHistoryEnabled(histEn, &err));
        QVERIFY(!histEn);
        QVERIFY(client.setClipboardHistoryEnabled(true, &err));
        QVERIFY(client.clearClipboardHistory(&err));

        QVERIFY(client.shareUrl(QStringLiteral("missing-phone"), QStringLiteral("javascript:alert(1)"), {}, &err).isEmpty());

        proc.terminate();
        QVERIFY(proc.waitForFinished(3000));
        QTRY_VERIFY_WITH_TIMEOUT(!client.isDaemonAvailable(), 3000);
    }

    void qr_encoder_renders_valid_pairing_qr() {
        const QString uri = QStringLiteral(
            "404connect://pair?data=eyJ2ZXJzaW9uIjoxLCJkZXZpY2VfaWQiOiI3ODRmODg4YS1lNzY1LTRlOGMtYmViZi1hYWZkYjA5YmMwZTEiLCJhZGRycyI6WyIxMC4xNzEuNTUuMjQ1OjE3MTYxIl19");
        const auto qr = connect404::QrCode::encodeText(uri);
        QVERIFY(qr.size() >= 29);
        // Verify 7x7 finder pattern centers/corners at top-left, top-right, bottom-left.
        QVERIFY(qr.moduleAt(0, 0));
        QVERIFY(qr.moduleAt(3, 3));
        QVERIFY(!qr.moduleAt(1, 1));
        QVERIFY(qr.moduleAt(qr.size() - 1, 0));
        QVERIFY(qr.moduleAt(0, qr.size() - 1));
        QVERIFY(qr.moduleAt(8, qr.size() - 8));  // Dark module

        const QImage img = qr.toImage(200, 4);
        QVERIFY(!img.isNull());
        QVERIFY(img.width() >= 140);
        QCOMPARE(img.width(), img.height());
    }
};

QTEST_MAIN(DesktopUiTests)
#include "test_desktop_ui.moc"
