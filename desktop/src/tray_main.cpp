#include "DbusClient.h"
#include "TrayApp.h"

#include <QApplication>
#include <QCommandLineParser>

int main(int argc, char *argv[]) {
    QApplication app(argc, argv);
    app.setQuitOnLastWindowClosed(false);
    app.setApplicationName(QStringLiteral("404-connect-tray"));
    app.setApplicationVersion(QStringLiteral("0.4.0"));

    QCommandLineParser parser;
    parser.addHelpOption();
    parser.addVersionOption();
    QCommandLineOption busOpt(QStringLiteral("dbus-name"), QStringLiteral("D-Bus service name"), QStringLiteral("name"), QStringLiteral("org._404OS.Connect"));
    parser.addOption(busOpt);
    parser.process(app);

    connect404::DbusClient client(parser.value(busOpt));
    connect404::TrayController tray(&client, true);
    return app.exec();
}
