#include "DbusClient.h"
#include "MainWindow.h"

#include <QApplication>
#include <QCommandLineParser>
#include <QDir>
#include <QTimer>

int main(int argc, char *argv[]) {
    QApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("404-connect-ui"));
    app.setApplicationVersion(QStringLiteral("0.5.0"));

    QCommandLineParser parser;
    parser.addHelpOption();
    parser.addVersionOption();
    QCommandLineOption busOpt(QStringLiteral("dbus-name"), QStringLiteral("D-Bus service name"), QStringLiteral("name"), QStringLiteral("org._404OS.Connect"));
    QCommandLineOption shotOpt(QStringLiteral("dump-screenshots"), QStringLiteral("Render all pages to PNGs in directory and exit"), QStringLiteral("dir"));
    parser.addOption(busOpt);
    parser.addOption(shotOpt);
    parser.process(app);

    connect404::DbusClient client(parser.value(busOpt));
    connect404::MainWindow window(&client, !parser.isSet(shotOpt));
    window.show();

    if (parser.isSet(shotOpt)) {
        const QString outDir = parser.value(shotOpt);
        QDir().mkpath(outDir);
        QTimer::singleShot(300, [&]() {
            const QStringList names = {
                QStringLiteral("01-overview.png"),
                QStringLiteral("02-devices.png"),
                QStringLiteral("03-file-transfer.png"),
                QStringLiteral("04-clipboard.png"),
                QStringLiteral("05-notifications.png"),
                QStringLiteral("06-media-browser.png"),
                QStringLiteral("07-camera.png"),
                QStringLiteral("08-screen-mirroring.png"),
                QStringLiteral("09-activity.png"),
                QStringLiteral("10-settings.png")
            };
            for (int i = 0; i < names.size(); ++i) {
                window.setCurrentPageIndex(i);
                app.processEvents();
                window.grab().save(outDir + QLatin1Char('/') + names[i]);
            }
            app.quit();
        });
    }

    return app.exec();
}
