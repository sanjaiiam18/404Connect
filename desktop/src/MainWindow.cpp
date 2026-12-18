#include "MainWindow.h"
#include "QrCode.h"

#include <QClipboard>
#include <QDateTime>
#include <QDesktopServices>
#include <QFileDialog>
#include <QFrame>
#include <QGridLayout>
#include <QGroupBox>
#include <QGuiApplication>
#include <QHBoxLayout>
#include <QHeaderView>
#include <QImage>
#include <QMessageBox>
#include <QMimeData>
#include <QPixmap>
#include <QScrollArea>
#include <QStyle>
#include <QUrl>
#include <QVBoxLayout>

namespace connect404 {

static void styleTable(QTableWidget *table) {
    table->setAlternatingRowColors(true);
    table->setShowGrid(false);
    table->setSelectionMode(QAbstractItemView::SingleSelection);
    table->setSelectionBehavior(QAbstractItemView::SelectRows);
    table->setEditTriggers(QAbstractItemView::NoEditTriggers);
    table->setFocusPolicy(Qt::NoFocus);
    table->verticalHeader()->setVisible(false);
    table->verticalHeader()->setDefaultSectionSize(36);
    table->horizontalHeader()->setHighlightSections(false);
    table->horizontalHeader()->setDefaultAlignment(Qt::AlignLeft | Qt::AlignVCenter);
    table->horizontalHeader()->setSectionResizeMode(QHeaderView::Stretch);
}

static QString formatUnixTime(qint64 secs) {
    if (secs <= 0) return QStringLiteral("Never");
    return QDateTime::fromSecsSinceEpoch(secs).toString(QStringLiteral("yyyy-MM-dd HH:mm:ss"));
}

MainWindow::MainWindow(DbusClient *client, bool enableSystemClipboard, QWidget *parent)
    : QMainWindow(parent), m_client(client), m_systemClipboardEnabled(enableSystemClipboard) {
    setWindowTitle(QStringLiteral("404 Connect — 404OS Ecosystem Control"));
    setAcceptDrops(true);
    resize(1160, 740);
    buildUi();
    applyTheme();

    connect(m_client, &DbusClient::daemonStateChanged, this, &MainWindow::refreshAll);
    connect(m_client, &DbusClient::clipboardUpdated, this, &MainWindow::onRemoteClipboardUpdated);
    connect(m_client, &DbusClient::transferProgress, this, &MainWindow::onTransferProgress);
    connect(m_client, &DbusClient::transferCompleted, this, &MainWindow::refreshAll);
    connect(m_client, &DbusClient::notificationReceived, this, &MainWindow::refreshAll);
    connect(m_client, &DbusClient::notificationDismissed, this, &MainWindow::refreshAll);
    connect(m_client, &DbusClient::deviceStatusUpdated, this, &MainWindow::onDeviceStatusUpdated);
    connect(m_client, &DbusClient::mediaStateUpdated, this, &MainWindow::onMediaStateUpdated);
    connect(m_client, &DbusClient::urlReceived, this, &MainWindow::onUrlReceived);
    connect(m_client, &DbusClient::telephonyEventReceived, this, &MainWindow::onTelephonyReceived);
    connect(m_client, &DbusClient::streamFrameReady, this, &MainWindow::onStreamFrameReady);
    connect(m_client, &DbusClient::streamingStopped, this, &MainWindow::onStreamingStopped);
    connect(m_client, &DbusClient::remoteInputStateChanged, this, &MainWindow::onRemoteInputStateChanged);

    if (m_systemClipboardEnabled && QGuiApplication::clipboard()) {
        connect(QGuiApplication::clipboard(), &QClipboard::dataChanged, this, &MainWindow::onLocalClipboardChanged);
    }

    m_refreshTimer = new QTimer(this);
    m_refreshTimer->setInterval(3000);
    connect(m_refreshTimer, &QTimer::timeout, this, &MainWindow::refreshAll);
    m_refreshTimer->start();

    refreshAll();
}

int MainWindow::currentPageIndex() const {
    return m_pages ? m_pages->currentIndex() : 0;
}

void MainWindow::setCurrentPageIndex(int idx) {
    if (m_navList && idx >= 0 && idx < m_navList->count()) {
        m_navList->setCurrentRow(idx);
    }
}

QString MainWindow::selectedDeviceId() const {
    if (!m_deviceSelector || m_deviceSelector->currentIndex() < 0) {
        return m_selectedDeviceId;
    }
    return m_deviceSelector->currentData().toString();
}

void MainWindow::setDarkTheme(bool dark) {
    m_darkTheme = dark;
    if (m_themeCombo) {
        m_themeCombo->blockSignals(true);
        m_themeCombo->setCurrentIndex(dark ? 0 : 1);
        m_themeCombo->blockSignals(false);
    }
    applyTheme();
}

void MainWindow::dragEnterEvent(QDragEnterEvent *event) {
    if (event->mimeData() && event->mimeData()->hasUrls()) {
        event->acceptProposedAction();
    }
}

void MainWindow::dropEvent(QDropEvent *event) {
    if (!event->mimeData() || !event->mimeData()->hasUrls()) return;
    QStringList files;
    for (const QUrl &u : event->mimeData()->urls()) {
        if (u.isLocalFile()) files.append(u.toLocalFile());
    }
    if (files.isEmpty()) return;
    const QString devId = selectedDeviceId();
    if (devId.isEmpty()) {
        m_bannerLabel->setText(QStringLiteral("Select a target peer in the sidebar before dropping files"));
        return;
    }
    QString err;
    const QStringList ids = m_client->sendFiles(devId, files, &err);
    m_bannerLabel->setText(ids.isEmpty() ? err : QStringLiteral("Queued %1 dropped transfer(s)").arg(ids.size()));
    refreshAll();
}

void MainWindow::buildUi() {
    auto *central = new QWidget(this);
    auto *rootLayout = new QHBoxLayout(central);
    rootLayout->setContentsMargins(0, 0, 0, 0);
    rootLayout->setSpacing(0);

    auto *sidebar = new QFrame(central);
    sidebar->setObjectName("Sidebar");
    sidebar->setFixedWidth(236);
    auto *sideLayout = new QVBoxLayout(sidebar);
    sideLayout->setContentsMargins(18, 22, 18, 18);
    sideLayout->setSpacing(10);

    auto *brand = new QLabel(QStringLiteral("404 CONNECT"), sidebar);
    brand->setObjectName("BrandTitle");
    sideLayout->addWidget(brand);

    auto *brandSub = new QLabel(QStringLiteral("404OS Ecosystem Control"), sidebar);
    brandSub->setObjectName("BrandSubtitle");
    sideLayout->addWidget(brandSub);

    m_daemonBadge = new QLabel(QStringLiteral("Checking daemon..."), sidebar);
    m_daemonBadge->setObjectName("StatusBadge");
    m_daemonBadge->setProperty("status", QStringLiteral("offline"));
    m_daemonBadge->setAlignment(Qt::AlignCenter);
    sideLayout->addWidget(m_daemonBadge);

    sideLayout->addSpacing(4);

    m_navList = new QListWidget(sidebar);
    m_navList->setObjectName("NavList");
    m_navList->addItems({
        QStringLiteral("Overview"),
        QStringLiteral("Devices"),
        QStringLiteral("File Transfer"),
        QStringLiteral("Clipboard"),
        QStringLiteral("Notifications"),
        QStringLiteral("Media & Browser"),
        QStringLiteral("Camera"),
        QStringLiteral("Screen Mirroring"),
        QStringLiteral("Activity"),
        QStringLiteral("Settings")
    });
    m_navList->setCurrentRow(0);
    sideLayout->addWidget(m_navList, 1);

    auto *peerFooter = new QFrame(sidebar);
    peerFooter->setObjectName("SidebarFooter");
    auto *peerLayout = new QVBoxLayout(peerFooter);
    peerLayout->setContentsMargins(10, 10, 10, 10);
    peerLayout->setSpacing(6);

    auto *devicePickLabel = new QLabel(QStringLiteral("ACTIVE PEER / SCOPE"), peerFooter);
    devicePickLabel->setObjectName("MutedUpperLabel");
    peerLayout->addWidget(devicePickLabel);

    m_deviceSelector = new QComboBox(peerFooter);
    m_deviceSelector->setMinimumHeight(34);
    connect(m_deviceSelector, &QComboBox::currentIndexChanged, this, [this](int) {
        m_selectedDeviceId = m_deviceSelector->currentData().toString();
        loadPreferencesForSelection();
    });
    peerLayout->addWidget(m_deviceSelector);
    sideLayout->addWidget(peerFooter);

    rootLayout->addWidget(sidebar);

    auto *contentWrap = new QWidget(central);
    contentWrap->setObjectName("ContentWrap");
    auto *contentLayout = new QVBoxLayout(contentWrap);
    contentLayout->setContentsMargins(24, 20, 24, 20);
    contentLayout->setSpacing(16);

    m_bannerLabel = new QLabel(QStringLiteral("Ready"), contentWrap);
    m_bannerLabel->setObjectName("BannerInfo");
    m_bannerLabel->setMinimumHeight(38);
    m_bannerLabel->setWordWrap(true);
    contentLayout->addWidget(m_bannerLabel);

    m_pages = new QStackedWidget(contentWrap);
    m_pages->setObjectName("PageStack");
    m_pages->addWidget(buildOverviewPage());
    m_pages->addWidget(buildDevicesPage());
    m_pages->addWidget(buildTransfersPage());
    m_pages->addWidget(buildClipboardPage());
    m_pages->addWidget(buildNotificationsPage());
    m_pages->addWidget(buildMediaBrowserPage());
    m_pages->addWidget(buildCameraPage());
    m_pages->addWidget(buildScreenMirrorPage());
    m_pages->addWidget(buildActivityPage());
    m_pages->addWidget(buildSettingsPage());

    connect(m_navList, &QListWidget::currentRowChanged, m_pages, &QStackedWidget::setCurrentIndex);

    contentLayout->addWidget(m_pages, 1);
    rootLayout->addWidget(contentWrap, 1);
    setCentralWidget(central);
}

QWidget *MainWindow::buildOverviewPage() {
    auto *page = new QWidget;
    auto *layout = new QVBoxLayout(page);
    layout->setContentsMargins(0, 0, 0, 0);
    layout->setSpacing(16);

    auto *telemetryRow = new QHBoxLayout;
    telemetryRow->setSpacing(14);
    auto makeCard = [&](const QString &title, QLabel *&valueOut) {
        auto *card = new QFrame;
        card->setObjectName("MetricCard");
        card->setMinimumHeight(96);
        auto *v = new QVBoxLayout(card);
        v->setContentsMargins(16, 14, 16, 14);
        v->setSpacing(8);
        auto *titleLbl = new QLabel(title.toUpper(), card);
        titleLbl->setObjectName("CardTitle");
        valueOut = new QLabel(QStringLiteral("—"), card);
        valueOut->setObjectName("CardValue");
        valueOut->setWordWrap(true);
        v->addWidget(titleLbl);
        v->addWidget(valueOut);
        v->addStretch(1);
        return card;
    };
    telemetryRow->addWidget(makeCard(QStringLiteral("Phone / Peer"), m_phoneSummaryLabel), 1);
    telemetryRow->addWidget(makeCard(QStringLiteral("Battery & Charging"), m_batteryLabel), 1);
    telemetryRow->addWidget(makeCard(QStringLiteral("Wi-Fi / Signal"), m_networkLabel), 1);
    telemetryRow->addWidget(makeCard(QStringLiteral("Last Sync"), m_lastSyncLabel), 1);
    layout->addLayout(telemetryRow);

    auto *hostBox = new QGroupBox(QStringLiteral("404OS Daemon && Quick Actions"));
    auto *hv = new QVBoxLayout(hostBox);
    hv->setContentsMargins(16, 22, 16, 16);
    hv->setSpacing(12);
    m_localNodeLabel = new QLabel(QStringLiteral("Daemon offline"));
    m_localNodeLabel->setObjectName("SectionSubLabel");
    m_localNodeLabel->setWordWrap(true);
    hv->addWidget(m_localNodeLabel);

    auto *btnRow = new QHBoxLayout;
    btnRow->setSpacing(10);
    auto *discoverBtn = new QPushButton(QStringLiteral("Discover LAN"));
    auto *qrBtn = new QPushButton(QStringLiteral("Create Pairing QR"));
    qrBtn->setObjectName("PrimaryButton");
    auto *sendQuickBtn = new QPushButton(QStringLiteral("Send Files..."));
    auto *refreshBtn = new QPushButton(QStringLiteral("Refresh Status"));
    for (auto *b : {discoverBtn, qrBtn, sendQuickBtn, refreshBtn}) {
        b->setMinimumHeight(36);
    }
    connect(discoverBtn, &QPushButton::clicked, this, &MainWindow::onDiscoverClicked);
    connect(qrBtn, &QPushButton::clicked, this, &MainWindow::onCreateQrClicked);
    connect(sendQuickBtn, &QPushButton::clicked, this, &MainWindow::onSendFilesClicked);
    connect(refreshBtn, &QPushButton::clicked, this, &MainWindow::onRefreshStatusClicked);
    btnRow->addWidget(discoverBtn, 1);
    btnRow->addWidget(qrBtn, 1);
    btnRow->addWidget(sendQuickBtn, 1);
    btnRow->addWidget(refreshBtn, 1);
    hv->addLayout(btnRow);

    auto *qrPanel = new QHBoxLayout;
    qrPanel->setSpacing(16);

    auto *qrCard = new QFrame;
    qrCard->setObjectName("QrCard");
    qrCard->setFixedSize(216, 216);
    auto *qrCardLayout = new QVBoxLayout(qrCard);
    qrCardLayout->setContentsMargins(8, 8, 8, 8);
    m_qrImageLabel = new QLabel(QStringLiteral("Waiting for\nQR code..."), qrCard);
    m_qrImageLabel->setObjectName("QrCanvas");
    m_qrImageLabel->setAlignment(Qt::AlignCenter);
    m_qrImageLabel->setWordWrap(true);
    qrCardLayout->addWidget(m_qrImageLabel);
    qrPanel->addWidget(qrCard);

    auto *qrInfoCol = new QVBoxLayout;
    qrInfoCol->setSpacing(10);
    auto *qrTitle = new QLabel(QStringLiteral("Mobile QR Pairing"));
    qrTitle->setObjectName("CardValue");
    qrInfoCol->addWidget(qrTitle);

    auto *qrHint = new QLabel(QStringLiteral(
        "Open 404 Connect on your Android phone -> Pair -> Scan QR Code, or copy the URI below for manual/emulator entry."));
    qrHint->setObjectName("MutedLabel");
    qrHint->setWordWrap(true);
    qrInfoCol->addWidget(qrHint);

    m_qrOutput = new QLineEdit;
    m_qrOutput->setReadOnly(true);
    m_qrOutput->setMinimumHeight(36);
    m_qrOutput->setPlaceholderText(QStringLiteral("404connect://pair?data=..."));
    qrInfoCol->addWidget(m_qrOutput);

    auto *qrActionRow = new QHBoxLayout;
    qrActionRow->setSpacing(10);
    auto *copyQrBtn = new QPushButton(QStringLiteral("Copy Pairing URI"));
    copyQrBtn->setMinimumHeight(34);
    connect(copyQrBtn, &QPushButton::clicked, this, &MainWindow::onCopyQrUriClicked);
    auto *regenQrBtn = new QPushButton(QStringLiteral("Regenerate QR"));
    regenQrBtn->setMinimumHeight(34);
    connect(regenQrBtn, &QPushButton::clicked, this, &MainWindow::onCreateQrClicked);
    qrActionRow->addWidget(copyQrBtn);
    qrActionRow->addWidget(regenQrBtn);
    qrActionRow->addStretch(1);
    qrInfoCol->addLayout(qrActionRow);
    qrInfoCol->addStretch(1);

    qrPanel->addLayout(qrInfoCol, 1);
    hv->addLayout(qrPanel);
    layout->addWidget(hostBox);

    auto *summaryBox = new QGroupBox(QStringLiteral("Ecosystem Snapshot (Transfers • Notifications • Streams)"));
    auto *sv = new QVBoxLayout(summaryBox);
    sv->setContentsMargins(16, 22, 16, 16);
    sv->setSpacing(8);
    m_overviewActivityLabel = new QLabel(QStringLiteral("No recent activity recorded yet."));
    m_overviewActivityLabel->setWordWrap(true);
    sv->addWidget(m_overviewActivityLabel);
    auto *tipLbl = new QLabel(QStringLiteral("Drag and drop any local files onto this window to transfer immediately to the active peer."));
    tipLbl->setObjectName("MutedLabel");
    tipLbl->setWordWrap(true);
    sv->addWidget(tipLbl);
    sv->addStretch(1);
    layout->addWidget(summaryBox, 1);
    return page;
}

QWidget *MainWindow::buildDevicesPage() {
    auto *page = new QWidget;
    auto *layout = new QVBoxLayout(page);
    layout->setContentsMargins(0, 0, 0, 0);
    layout->setSpacing(16);

    auto *devBox = new QGroupBox(QStringLiteral("Paired && Discovered Devices"));
    auto *devLayout = new QVBoxLayout(devBox);
    devLayout->setContentsMargins(16, 22, 16, 16);
    devLayout->setSpacing(12);
    m_devicesTable = new QTableWidget(0, 5);
    m_devicesTable->setHorizontalHeaderLabels({
        QStringLiteral("Name"), QStringLiteral("ID"), QStringLiteral("Type"),
        QStringLiteral("State"), QStringLiteral("Paired")
    });
    styleTable(m_devicesTable);
    devLayout->addWidget(m_devicesTable, 1);

    auto *connRow = new QHBoxLayout;
    connRow->setSpacing(10);
    auto *connectBtn = new QPushButton(QStringLiteral("Connect"));
    connectBtn->setObjectName("PrimaryButton");
    auto *disconnectBtn = new QPushButton(QStringLiteral("Disconnect"));
    connectBtn->setMinimumHeight(36);
    disconnectBtn->setMinimumHeight(36);
    connect(connectBtn, &QPushButton::clicked, this, &MainWindow::onConnectSelectedClicked);
    connect(disconnectBtn, &QPushButton::clicked, this, &MainWindow::onDisconnectSelectedClicked);
    connRow->addWidget(connectBtn, 1);
    connRow->addWidget(disconnectBtn, 1);
    devLayout->addLayout(connRow);

    auto *renameRow = new QHBoxLayout;
    renameRow->setSpacing(10);
    m_renameInput = new QLineEdit;
    m_renameInput->setMinimumHeight(36);
    m_renameInput->setPlaceholderText(QStringLiteral("New device nickname..."));
    auto *renameBtn = new QPushButton(QStringLiteral("Rename Device"));
    renameBtn->setMinimumHeight(36);
    renameBtn->setMinimumWidth(148);
    connect(renameBtn, &QPushButton::clicked, this, &MainWindow::onRenameSelectedClicked);
    renameRow->addWidget(m_renameInput, 1);
    renameRow->addWidget(renameBtn);
    devLayout->addLayout(renameRow);

    auto *pairRow = new QHBoxLayout;
    pairRow->setSpacing(10);
    m_pairCodeInput = new QLineEdit;
    m_pairCodeInput->setMinimumHeight(36);
    m_pairCodeInput->setPlaceholderText(QStringLiteral("6-digit verification code (leave empty to initiate)"));
    auto *pairBtn = new QPushButton(QStringLiteral("Pair / Approve"));
    pairBtn->setMinimumHeight(36);
    pairBtn->setMinimumWidth(148);
    auto *unpairBtn = new QPushButton(QStringLiteral("Revoke Pairing"));
    unpairBtn->setObjectName("DangerButton");
    unpairBtn->setMinimumHeight(36);
    unpairBtn->setMinimumWidth(148);
    connect(pairBtn, &QPushButton::clicked, this, &MainWindow::onPairSelectedClicked);
    connect(unpairBtn, &QPushButton::clicked, this, &MainWindow::onUnpairSelectedClicked);
    pairRow->addWidget(m_pairCodeInput, 1);
    pairRow->addWidget(pairBtn);
    pairRow->addWidget(unpairBtn);
    devLayout->addLayout(pairRow);

    layout->addWidget(devBox, 1);
    return page;
}

QWidget *MainWindow::buildTransfersPage() {
    auto *page = new QWidget;
    auto *layout = new QVBoxLayout(page);
    layout->setContentsMargins(0, 0, 0, 0);
    layout->setSpacing(16);

    auto *cfgBox = new QGroupBox(QStringLiteral("Wireless File Transfer (Drag && Drop Enabled)"));
    auto *cv = new QVBoxLayout(cfgBox);
    cv->setContentsMargins(16, 22, 16, 16);
    cv->setSpacing(10);
    m_ftEnableCheck = new QCheckBox(QStringLiteral("Enable wireless file transfers (404B mTLS streams)"));
    m_ftAutoAcceptCheck = new QCheckBox(QStringLiteral("Automatically accept incoming files from paired devices"));
    cv->addWidget(m_ftEnableCheck);
    cv->addWidget(m_ftAutoAcceptCheck);

    auto *dirRow = new QHBoxLayout;
    dirRow->setSpacing(10);
    auto *dirLbl = new QLabel(QStringLiteral("Download folder:"));
    dirLbl->setMinimumWidth(120);
    dirRow->addWidget(dirLbl);
    m_downloadDirEdit = new QLineEdit;
    m_downloadDirEdit->setMinimumHeight(36);
    auto *browseBtn = new QPushButton(QStringLiteral("Browse..."));
    browseBtn->setMinimumHeight(36);
    auto *saveBtn = new QPushButton(QStringLiteral("Save"));
    saveBtn->setMinimumHeight(36);
    connect(browseBtn, &QPushButton::clicked, this, &MainWindow::onBrowseDownloadDirClicked);
    connect(saveBtn, &QPushButton::clicked, this, &MainWindow::onSavePreferencesClicked);
    dirRow->addWidget(m_downloadDirEdit, 1);
    dirRow->addWidget(browseBtn);
    dirRow->addWidget(saveBtn);
    cv->addLayout(dirRow);

    auto *sendBtn = new QPushButton(QStringLiteral("Send Files to Selected Device (or Drop Anywhere on Window)..."));
    sendBtn->setObjectName("PrimaryButton");
    sendBtn->setMinimumHeight(38);
    connect(sendBtn, &QPushButton::clicked, this, &MainWindow::onSendFilesClicked);
    cv->addWidget(sendBtn);
    layout->addWidget(cfgBox);

    auto *histBox = new QGroupBox(QStringLiteral("Transfer Queue && History"));
    auto *hv = new QVBoxLayout(histBox);
    hv->setContentsMargins(16, 22, 16, 16);
    hv->setSpacing(12);
    m_transfersTable = new QTableWidget(0, 6);
    m_transfersTable->setHorizontalHeaderLabels({
        QStringLiteral("File"), QStringLiteral("Direction"), QStringLiteral("Progress"),
        QStringLiteral("State"), QStringLiteral("SHA-256"), QStringLiteral("Transfer ID")
    });
    styleTable(m_transfersTable);
    hv->addWidget(m_transfersTable, 1);

    auto *ctrlRow = new QHBoxLayout;
    ctrlRow->setSpacing(10);
    auto *pauseBtn = new QPushButton(QStringLiteral("Pause"));
    auto *resumeBtn = new QPushButton(QStringLiteral("Resume"));
    auto *retryBtn = new QPushButton(QStringLiteral("Retry"));
    auto *cancelBtn = new QPushButton(QStringLiteral("Cancel"));
    cancelBtn->setObjectName("DangerButton");
    for (auto *b : {pauseBtn, resumeBtn, retryBtn, cancelBtn}) {
        b->setMinimumHeight(36);
    }
    connect(pauseBtn, &QPushButton::clicked, this, &MainWindow::onPauseTransferClicked);
    connect(resumeBtn, &QPushButton::clicked, this, &MainWindow::onResumeTransferClicked);
    connect(retryBtn, &QPushButton::clicked, this, &MainWindow::onRetryTransferClicked);
    connect(cancelBtn, &QPushButton::clicked, this, &MainWindow::onCancelTransferClicked);
    ctrlRow->addWidget(pauseBtn, 1);
    ctrlRow->addWidget(resumeBtn, 1);
    ctrlRow->addWidget(retryBtn, 1);
    ctrlRow->addWidget(cancelBtn, 1);
    hv->addLayout(ctrlRow);

    layout->addWidget(histBox, 1);
    return page;
}

QWidget *MainWindow::buildClipboardPage() {
    auto *page = new QWidget;
    auto *layout = new QVBoxLayout(page);
    layout->setContentsMargins(0, 0, 0, 0);
    layout->setSpacing(16);

    auto *box = new QGroupBox(QStringLiteral("Universal Clipboard Settings"));
    auto *v = new QVBoxLayout(box);
    v->setContentsMargins(16, 22, 16, 16);
    v->setSpacing(10);
    m_clipEnableCheck = new QCheckBox(QStringLiteral("Enable Universal Clipboard synchronization"));
    m_clipHistoryOptInCheck = new QCheckBox(QStringLiteral("Retain recent clipboard history in memory (opt-in; off by default)"));
    connect(m_clipHistoryOptInCheck, &QCheckBox::clicked, this, [this](bool checked) {
        m_client->setClipboardHistoryEnabled(checked);
        refreshAll();
    });
    v->addWidget(m_clipEnableCheck);
    v->addWidget(m_clipHistoryOptInCheck);

    auto *limitRow = new QHBoxLayout;
    limitRow->setSpacing(10);
    limitRow->addWidget(new QLabel(QStringLiteral("Maximum payload size (bytes):")));
    m_clipMaxBytesSpin = new QSpinBox;
    m_clipMaxBytesSpin->setRange(256, 32768);
    m_clipMaxBytesSpin->setSingleStep(1024);
    m_clipMaxBytesSpin->setValue(32768);
    m_clipMaxBytesSpin->setMinimumHeight(34);
    m_clipMaxBytesSpin->setMinimumWidth(120);
    limitRow->addWidget(m_clipMaxBytesSpin);
    limitRow->addStretch(1);
    auto *saveBtn = new QPushButton(QStringLiteral("Save Clipboard Settings"));
    saveBtn->setMinimumHeight(36);
    connect(saveBtn, &QPushButton::clicked, this, &MainWindow::onSavePreferencesClicked);
    limitRow->addWidget(saveBtn);
    v->addLayout(limitRow);

    auto *note = new QLabel(QStringLiteral("Sensitive entries (passwords, keys, tokens, x-kde-passwordManagerHint) are excluded automatically."));
    note->setObjectName("MutedLabel");
    note->setWordWrap(true);
    v->addWidget(note);
    layout->addWidget(box);

    auto *sendBox = new QGroupBox(QStringLiteral("Manual Sync && Recent History"));
    auto *sv = new QVBoxLayout(sendBox);
    sv->setContentsMargins(16, 22, 16, 16);
    sv->setSpacing(10);
    m_clipDraftEdit = new QLineEdit;
    m_clipDraftEdit->setMinimumHeight(36);
    m_clipDraftEdit->setPlaceholderText(QStringLiteral("Enter text to push to connected Android device..."));
    sv->addWidget(m_clipDraftEdit);

    auto *btnRow = new QHBoxLayout;
    btnRow->setSpacing(10);
    auto *pushBtn = new QPushButton(QStringLiteral("Push to Peer"));
    pushBtn->setObjectName("PrimaryButton");
    auto *pullBtn = new QPushButton(QStringLiteral("Request Sync"));
    auto *clearBtn = new QPushButton(QStringLiteral("Clear History"));
    for (auto *b : {pushBtn, pullBtn, clearBtn}) {
        b->setMinimumHeight(36);
    }
    connect(pushBtn, &QPushButton::clicked, this, &MainWindow::onPushClipboardClicked);
    connect(pullBtn, &QPushButton::clicked, this, &MainWindow::onRequestClipboardClicked);
    connect(clearBtn, &QPushButton::clicked, this, &MainWindow::onClearClipboardHistoryClicked);
    btnRow->addWidget(pushBtn, 1);
    btnRow->addWidget(pullBtn, 1);
    btnRow->addWidget(clearBtn, 1);
    sv->addLayout(btnRow);

    m_clipLatestLabel = new QLabel(QStringLiteral("Latest synced clipboard: —"));
    m_clipLatestLabel->setObjectName("SectionSubLabel");
    m_clipLatestLabel->setWordWrap(true);
    sv->addWidget(m_clipLatestLabel);

    m_clipHistoryTable = new QTableWidget(0, 3);
    m_clipHistoryTable->setHorizontalHeaderLabels({QStringLiteral("Direction"), QStringLiteral("Preview"), QStringLiteral("Timestamp")});
    styleTable(m_clipHistoryTable);
    sv->addWidget(m_clipHistoryTable, 1);
    layout->addWidget(sendBox, 1);
    return page;
}

QWidget *MainWindow::buildNotificationsPage() {
    auto *page = new QWidget;
    auto *layout = new QVBoxLayout(page);
    layout->setContentsMargins(0, 0, 0, 0);
    layout->setSpacing(16);

    auto *cfgBox = new QGroupBox(QStringLiteral("Notification Bridge, Quiet Mode && Telephony Alerts"));
    auto *cv = new QVBoxLayout(cfgBox);
    cv->setContentsMargins(16, 22, 16, 16);
    cv->setSpacing(10);
    m_notifEnableCheck = new QCheckBox(QStringLiteral("Display Android notifications in Plasma notification center"));
    m_notifBodyCheck = new QCheckBox(QStringLiteral("Show notification message body (uncheck for privacy redaction)"));
    m_notifDismissCheck = new QCheckBox(QStringLiteral("Synchronize dismissals back to Android"));
    m_notifQuietCheck = new QCheckBox(QStringLiteral("Quiet Mode (pause incoming popups locally)"));
    connect(m_notifQuietCheck, &QCheckBox::clicked, this, [this](bool q) { m_quietMode = q; });
    cv->addWidget(m_notifEnableCheck);
    cv->addWidget(m_notifBodyCheck);
    cv->addWidget(m_notifDismissCheck);
    cv->addWidget(m_notifQuietCheck);

    auto *blkRow = new QHBoxLayout;
    blkRow->setSpacing(10);
    auto *blkLbl = new QLabel(QStringLiteral("Blocked packages:"));
    blkLbl->setMinimumWidth(130);
    blkRow->addWidget(blkLbl);
    m_blockedPkgsEdit = new QLineEdit;
    m_blockedPkgsEdit->setMinimumHeight(36);
    m_blockedPkgsEdit->setPlaceholderText(QStringLiteral("com.bank.app, com.auth.app"));
    auto *saveBtn = new QPushButton(QStringLiteral("Save"));
    saveBtn->setMinimumHeight(36);
    connect(saveBtn, &QPushButton::clicked, this, &MainWindow::onSavePreferencesClicked);
    blkRow->addWidget(m_blockedPkgsEdit, 1);
    blkRow->addWidget(saveBtn);
    cv->addLayout(blkRow);
    layout->addWidget(cfgBox);

    auto *feedBox = new QGroupBox(QStringLiteral("Mirrored Notifications"));
    auto *fv = new QVBoxLayout(feedBox);
    fv->setContentsMargins(16, 22, 16, 16);
    fv->setSpacing(10);
    m_notificationsTable = new QTableWidget(0, 6);
    m_notificationsTable->setHorizontalHeaderLabels({
        QStringLiteral("App"), QStringLiteral("Title"), QStringLiteral("Body"),
        QStringLiteral("Status"), QStringLiteral("Device ID"), QStringLiteral("Notification ID")
    });
    styleTable(m_notificationsTable);
    fv->addWidget(m_notificationsTable, 1);
    auto *dismissBtn = new QPushButton(QStringLiteral("Dismiss Selected Notification"));
    dismissBtn->setMinimumHeight(36);
    connect(dismissBtn, &QPushButton::clicked, this, &MainWindow::onDismissNotificationClicked);
    fv->addWidget(dismissBtn);
    layout->addWidget(feedBox, 1);

    auto *teleBox = new QGroupBox(QStringLiteral("Call && SMS Events from Android"));
    auto *tv = new QVBoxLayout(teleBox);
    tv->setContentsMargins(16, 22, 16, 16);
    tv->setSpacing(10);
    m_telephonyTable = new QTableWidget(0, 4);
    m_telephonyTable->setHorizontalHeaderLabels({QStringLiteral("Type"), QStringLiteral("Title"), QStringLiteral("Details"), QStringLiteral("Timestamp")});
    styleTable(m_telephonyTable);
    tv->addWidget(m_telephonyTable, 1);
    layout->addWidget(teleBox, 1);
    return page;
}

QWidget *MainWindow::buildMediaBrowserPage() {
    auto *page = new QWidget;
    auto *layout = new QVBoxLayout(page);
    layout->setContentsMargins(0, 0, 0, 0);
    layout->setSpacing(16);

    auto *mediaBox = new QGroupBox(QStringLiteral("Android Media Continuity (MPRIS2 && Volume)"));
    auto *mv = new QVBoxLayout(mediaBox);
    mv->setContentsMargins(16, 22, 16, 16);
    mv->setSpacing(10);
    m_mediaTrackLabel = new QLabel(QStringLiteral("No active supported Android media session"));
    m_mediaTrackLabel->setObjectName("CardValue");
    m_mediaTrackLabel->setWordWrap(true);
    m_mediaVolumeLabel = new QLabel(QStringLiteral("Volume: Unavailable"));
    m_mediaVolumeLabel->setObjectName("MutedLabel");
    mv->addWidget(m_mediaTrackLabel);
    mv->addWidget(m_mediaVolumeLabel);

    auto *mRow = new QHBoxLayout;
    mRow->setSpacing(10);
    m_mediaPrevBtn = new QPushButton(QStringLiteral("Previous"));
    m_mediaPlayPauseBtn = new QPushButton(QStringLiteral("Play"));
    m_mediaPlayPauseBtn->setObjectName("PrimaryButton");
    m_mediaNextBtn = new QPushButton(QStringLiteral("Next"));
    m_mediaVolDownBtn = new QPushButton(QStringLiteral("Vol -"));
    m_mediaVolUpBtn = new QPushButton(QStringLiteral("Vol +"));
    connect(m_mediaPrevBtn, &QPushButton::clicked, this, [this]() { onMediaActionClicked(QStringLiteral("previous")); });
    connect(m_mediaPlayPauseBtn, &QPushButton::clicked, this, [this]() {
        onMediaActionClicked(m_mediaCurrentlyPlaying ? QStringLiteral("pause") : QStringLiteral("play"));
    });
    connect(m_mediaNextBtn, &QPushButton::clicked, this, [this]() { onMediaActionClicked(QStringLiteral("next")); });
    connect(m_mediaVolDownBtn, &QPushButton::clicked, this, [this]() {
        m_client->sendMediaVolume(selectedDeviceId(), QStringLiteral("volume_down"));
    });
    connect(m_mediaVolUpBtn, &QPushButton::clicked, this, [this]() {
        m_client->sendMediaVolume(selectedDeviceId(), QStringLiteral("volume_up"));
    });
    for (auto *b : {m_mediaPrevBtn, m_mediaPlayPauseBtn, m_mediaNextBtn, m_mediaVolDownBtn, m_mediaVolUpBtn}) {
        b->setMinimumHeight(36);
        b->setEnabled(false);
        mRow->addWidget(b, 1);
    }
    mv->addLayout(mRow);
    layout->addWidget(mediaBox);

    auto *urlBox = new QGroupBox(QStringLiteral("Browser Continuity (URL Sharing w/ Confirmation)"));
    auto *uv = new QVBoxLayout(urlBox);
    uv->setContentsMargins(16, 22, 16, 16);
    uv->setSpacing(10);
    auto *sendUrlRow = new QHBoxLayout;
    sendUrlRow->setSpacing(10);
    m_urlInputEdit = new QLineEdit;
    m_urlInputEdit->setMinimumHeight(36);
    m_urlInputEdit->setPlaceholderText(QStringLiteral("https://example.org"));
    m_urlTitleEdit = new QLineEdit;
    m_urlTitleEdit->setMinimumHeight(36);
    m_urlTitleEdit->setPlaceholderText(QStringLiteral("Optional title"));
    auto *sendUrlBtn = new QPushButton(QStringLiteral("Send URL to Android"));
    sendUrlBtn->setObjectName("PrimaryButton");
    sendUrlBtn->setMinimumHeight(36);
    connect(sendUrlBtn, &QPushButton::clicked, this, &MainWindow::onShareUrlClicked);
    sendUrlRow->addWidget(m_urlInputEdit, 2);
    sendUrlRow->addWidget(m_urlTitleEdit, 1);
    sendUrlRow->addWidget(sendUrlBtn);
    uv->addLayout(sendUrlRow);

    m_urlsTable = new QTableWidget(0, 4);
    m_urlsTable->setHorizontalHeaderLabels({QStringLiteral("Direction"), QStringLiteral("Title"), QStringLiteral("URL"), QStringLiteral("Timestamp")});
    styleTable(m_urlsTable);
    uv->addWidget(m_urlsTable, 1);

    auto *openUrlBtn = new QPushButton(QStringLiteral("Confirm && Open Selected Link in Browser..."));
    openUrlBtn->setMinimumHeight(36);
    connect(openUrlBtn, &QPushButton::clicked, this, &MainWindow::onOpenSelectedUrlClicked);
    uv->addWidget(openUrlBtn);
    layout->addWidget(urlBox, 1);
    return page;
}

QWidget *MainWindow::buildCameraPage() {
    auto *page = new QWidget;
    auto *layout = new QVBoxLayout(page);
    layout->setContentsMargins(0, 0, 0, 0);
    layout->setSpacing(16);

    auto *cfgBox = new QGroupBox(QStringLiteral("Phone as Webcam (404S mTLS Stream && PipeWire/V4L2 Probe)"));
    auto *cv = new QVBoxLayout(cfgBox);
    cv->setContentsMargins(16, 22, 16, 16);
    cv->setSpacing(10);
    m_camProbeLabel = new QLabel(QStringLiteral("Probing Linux virtual camera capabilities..."));
    m_camProbeLabel->setObjectName("SectionSubLabel");
    m_camProbeLabel->setWordWrap(true);
    cv->addWidget(m_camProbeLabel);

    auto *ctlRow = new QHBoxLayout;
    ctlRow->setSpacing(10);
    m_camFacingCombo = new QComboBox;
    m_camFacingCombo->setMinimumHeight(34);
    m_camFacingCombo->addItems({QStringLiteral("rear"), QStringLiteral("front")});
    m_camResCombo = new QComboBox;
    m_camResCombo->setMinimumHeight(34);
    m_camResCombo->addItems({QStringLiteral("1280x720"), QStringLiteral("1920x1080"), QStringLiteral("640x360")});
    m_camFpsSpin = new QSpinBox;
    m_camFpsSpin->setMinimumHeight(34);
    m_camFpsSpin->setRange(5, 60);
    m_camFpsSpin->setValue(24);
    auto *startCamBtn = new QPushButton(QStringLiteral("Start Camera Stream"));
    startCamBtn->setObjectName("PrimaryButton");
    startCamBtn->setMinimumHeight(36);
    auto *stopCamBtn = new QPushButton(QStringLiteral("Stop Camera"));
    stopCamBtn->setObjectName("DangerButton");
    stopCamBtn->setMinimumHeight(36);
    connect(startCamBtn, &QPushButton::clicked, this, &MainWindow::onStartCameraClicked);
    connect(stopCamBtn, &QPushButton::clicked, this, &MainWindow::onStopCameraClicked);
    ctlRow->addWidget(new QLabel(QStringLiteral("Lens:")));
    ctlRow->addWidget(m_camFacingCombo);
    ctlRow->addWidget(new QLabel(QStringLiteral("Resolution:")));
    ctlRow->addWidget(m_camResCombo);
    ctlRow->addWidget(new QLabel(QStringLiteral("FPS:")));
    ctlRow->addWidget(m_camFpsSpin);
    ctlRow->addStretch(1);
    ctlRow->addWidget(startCamBtn);
    ctlRow->addWidget(stopCamBtn);
    cv->addLayout(ctlRow);

    m_camStatsLabel = new QLabel(QStringLiteral("Webcam status: Idle"));
    m_camStatsLabel->setObjectName("MutedLabel");
    cv->addWidget(m_camStatsLabel);
    layout->addWidget(cfgBox);

    m_camPreviewLabel = new QLabel(QStringLiteral("Start CameraX stream from Android or click Start Camera Stream above."));
    m_camPreviewLabel->setAlignment(Qt::AlignCenter);
    m_camPreviewLabel->setMinimumHeight(320);
    m_camPreviewLabel->setObjectName("PreviewCanvas");
    layout->addWidget(m_camPreviewLabel, 1);
    return page;
}

QWidget *MainWindow::buildScreenMirrorPage() {
    auto *page = new QWidget;
    auto *layout = new QVBoxLayout(page);
    layout->setContentsMargins(0, 0, 0, 0);
    layout->setSpacing(16);

    auto *cfgBox = new QGroupBox(QStringLiteral("Android Screen Mirroring (404S Binary Transport)"));
    auto *cv = new QVBoxLayout(cfgBox);
    cv->setContentsMargins(16, 22, 16, 16);
    cv->setSpacing(10);
    auto *ctlRow = new QHBoxLayout;
    ctlRow->setSpacing(10);
    m_mirrorResCombo = new QComboBox;
    m_mirrorResCombo->setMinimumHeight(34);
    m_mirrorResCombo->addItems({QStringLiteral("720x1280"), QStringLiteral("1080x1920"), QStringLiteral("540x960")});
    m_mirrorQualitySpin = new QSpinBox;
    m_mirrorQualitySpin->setMinimumHeight(34);
    m_mirrorQualitySpin->setRange(20, 95);
    m_mirrorQualitySpin->setValue(75);
    m_mirrorFpsSpin = new QSpinBox;
    m_mirrorFpsSpin->setMinimumHeight(34);
    m_mirrorFpsSpin->setRange(5, 60);
    m_mirrorFpsSpin->setValue(20);
    auto *startBtn = new QPushButton(QStringLiteral("Request Screen Mirror"));
    startBtn->setObjectName("PrimaryButton");
    startBtn->setMinimumHeight(36);
    auto *stopBtn = new QPushButton(QStringLiteral("Stop Mirror"));
    stopBtn->setObjectName("DangerButton");
    stopBtn->setMinimumHeight(36);
    auto *fsBtn = new QPushButton(QStringLiteral("Full-Screen Viewer"));
    fsBtn->setMinimumHeight(36);
    connect(startBtn, &QPushButton::clicked, this, &MainWindow::onStartMirrorClicked);
    connect(stopBtn, &QPushButton::clicked, this, &MainWindow::onStopMirrorClicked);
    connect(fsBtn, &QPushButton::clicked, this, &MainWindow::onToggleMirrorFullscreenClicked);
    ctlRow->addWidget(new QLabel(QStringLiteral("Size:")));
    ctlRow->addWidget(m_mirrorResCombo);
    ctlRow->addWidget(new QLabel(QStringLiteral("Quality:")));
    ctlRow->addWidget(m_mirrorQualitySpin);
    ctlRow->addWidget(new QLabel(QStringLiteral("FPS:")));
    ctlRow->addWidget(m_mirrorFpsSpin);
    ctlRow->addStretch(1);
    ctlRow->addWidget(startBtn);
    ctlRow->addWidget(stopBtn);
    ctlRow->addWidget(fsBtn);
    cv->addLayout(ctlRow);

    m_mirrorStatsLabel = new QLabel(QStringLiteral("Screen mirror status: Idle"));
    m_mirrorStatsLabel->setObjectName("MutedLabel");
    cv->addWidget(m_mirrorStatsLabel);
    layout->addWidget(cfgBox);

    m_mirrorPreviewLabel = new QLabel(QStringLiteral("Screen mirror preview appears here once MediaProjection starts on Android."));
    m_mirrorPreviewLabel->setAlignment(Qt::AlignCenter);
    m_mirrorPreviewLabel->setMinimumHeight(280);
    m_mirrorPreviewLabel->setObjectName("PreviewCanvas");
    layout->addWidget(m_mirrorPreviewLabel, 1);

    auto *riBox = new QGroupBox(QStringLiteral("Authorized Remote Input (Explicit Consent + Expiry)"));
    auto *rv = new QVBoxLayout(riBox);
    rv->setContentsMargins(16, 22, 16, 16);
    rv->setSpacing(10);
    m_remoteInputStatusLabel = new QLabel(QStringLiteral("Remote Input Session: Inactive"));
    m_remoteInputStatusLabel->setObjectName("MutedLabel");
    rv->addWidget(m_remoteInputStatusLabel);
    auto *rRow = new QHBoxLayout;
    rRow->setSpacing(10);
    auto *reqBtn = new QPushButton(QStringLiteral("Request 120s Consent"));
    reqBtn->setObjectName("PrimaryButton");
    reqBtn->setMinimumHeight(36);
    m_remoteTapCenterBtn = new QPushButton(QStringLiteral("Send Tap (Center)"));
    m_remoteBackBtn = new QPushButton(QStringLiteral("Key: Back"));
    m_remoteHomeBtn = new QPushButton(QStringLiteral("Key: Home"));
    m_remoteRecentsBtn = new QPushButton(QStringLiteral("Key: Recents"));
    m_remoteStopBtn = new QPushButton(QStringLiteral("Terminate Session"));
    m_remoteStopBtn->setObjectName("DangerButton");
    connect(reqBtn, &QPushButton::clicked, this, &MainWindow::onRequestRemoteInputClicked);
    connect(m_remoteTapCenterBtn, &QPushButton::clicked, this, [this]() {
        m_client->sendRemoteInput(selectedDeviceId(), m_activeRemoteInputSessionId, QStringLiteral("tap"), 0.5, 0.5);
    });
    connect(m_remoteBackBtn, &QPushButton::clicked, this, [this]() {
        m_client->sendRemoteInput(selectedDeviceId(), m_activeRemoteInputSessionId, QStringLiteral("key"), 0.0, 0.0, 0.0, 0.0, {}, QStringLiteral("back"));
    });
    connect(m_remoteHomeBtn, &QPushButton::clicked, this, [this]() {
        m_client->sendRemoteInput(selectedDeviceId(), m_activeRemoteInputSessionId, QStringLiteral("key"), 0.0, 0.0, 0.0, 0.0, {}, QStringLiteral("home"));
    });
    connect(m_remoteRecentsBtn, &QPushButton::clicked, this, [this]() {
        m_client->sendRemoteInput(selectedDeviceId(), m_activeRemoteInputSessionId, QStringLiteral("key"), 0.0, 0.0, 0.0, 0.0, {}, QStringLiteral("recents"));
    });
    connect(m_remoteStopBtn, &QPushButton::clicked, this, &MainWindow::onStopRemoteInputClicked);
    rRow->addWidget(reqBtn, 1);
    for (auto *b : {m_remoteTapCenterBtn, m_remoteBackBtn, m_remoteHomeBtn, m_remoteRecentsBtn, m_remoteStopBtn}) {
        b->setMinimumHeight(36);
        b->setEnabled(false);
        rRow->addWidget(b, 1);
    }
    rv->addLayout(rRow);
    layout->addWidget(riBox);
    return page;
}

QWidget *MainWindow::buildActivityPage() {
    auto *page = new QWidget;
    auto *layout = new QVBoxLayout(page);
    layout->setContentsMargins(0, 0, 0, 0);
    layout->setSpacing(16);

    auto *diagBox = new QGroupBox(QStringLiteral("Daemon && Network Diagnostics"));
    auto *dv = new QVBoxLayout(diagBox);
    dv->setContentsMargins(16, 22, 16, 16);
    dv->setSpacing(8);
    m_diagSummaryLabel = new QLabel(QStringLiteral("Waiting for daemon..."));
    m_diagSummaryLabel->setObjectName("MonospaceLabel");
    m_diagSummaryLabel->setWordWrap(true);
    dv->addWidget(m_diagSummaryLabel);
    layout->addWidget(diagBox);

    auto *logBox = new QGroupBox(QStringLiteral("Synchronization, Connection && Error Activity"));
    auto *lv = new QVBoxLayout(logBox);
    lv->setContentsMargins(16, 22, 16, 16);
    lv->setSpacing(10);
    m_eventsTable = new QTableWidget(0, 5);
    m_eventsTable->setHorizontalHeaderLabels({
        QStringLiteral("Event Type"), QStringLiteral("Direction"), QStringLiteral("Status"),
        QStringLiteral("Summary"), QStringLiteral("Timestamp")
    });
    styleTable(m_eventsTable);
    lv->addWidget(m_eventsTable, 1);
    layout->addWidget(logBox, 1);
    return page;
}

QWidget *MainWindow::buildSettingsPage() {
    auto *scroll = new QScrollArea;
    scroll->setWidgetResizable(true);
    scroll->setFrameShape(QFrame::NoFrame);
    auto *page = new QWidget;
    page->setObjectName("ScrollContent");
    auto *layout = new QVBoxLayout(page);
    layout->setContentsMargins(0, 0, 8, 0);
    layout->setSpacing(16);

    auto *appBox = new QGroupBox(QStringLiteral("Appearance && Theme"));
    auto *av = new QHBoxLayout(appBox);
    av->setContentsMargins(16, 22, 16, 16);
    av->setSpacing(12);
    av->addWidget(new QLabel(QStringLiteral("Theme:")));
    m_themeCombo = new QComboBox;
    m_themeCombo->setMinimumHeight(34);
    m_themeCombo->setMinimumWidth(240);
    m_themeCombo->addItems({QStringLiteral("Dark (404OS Cyan)"), QStringLiteral("Light (High-Contrast Clean)")});
    connect(m_themeCombo, &QComboBox::currentIndexChanged, this, [this](int idx) {
        setDarkTheme(idx == 0);
    });
    av->addWidget(m_themeCombo);
    av->addStretch(1);
    layout->addWidget(appBox);

    auto *secBox = new QGroupBox(QStringLiteral("Security && Identity Guarantees"));
    auto *sv = new QVBoxLayout(secBox);
    sv->setContentsMargins(16, 22, 16, 16);
    sv->setSpacing(8);
    m_securityIdentityLabel = new QLabel(QStringLiteral("Inspecting local certificate identity..."));
    m_securityIdentityLabel->setObjectName("MonospaceLabel");
    m_securityIdentityLabel->setWordWrap(true);
    sv->addWidget(m_securityIdentityLabel);
    auto *invariants = new QLabel(QStringLiteral(
        "• Mutual TLS 1.3 with certificate fingerprint pinning\n"
        "• Binary 404B (SHA-256 verified files) & 404S (camera/screen frames) over mTLS\n"
        "• HTTP/HTTPS URL confirmation before opening links; zero remote shell execution\n"
        "• Explicit TTL consent + emergency termination for Remote Input"));
    invariants->setObjectName("MutedLabel");
    invariants->setWordWrap(true);
    sv->addWidget(invariants);
    layout->addWidget(secBox);

    auto *plugBox = new QGroupBox(QStringLiteral("Capability Plugins && Per-Peer Telemetry"));
    auto *pv = new QVBoxLayout(plugBox);
    pv->setContentsMargins(16, 22, 16, 16);
    pv->setSpacing(12);
    auto *plugGrid = new QGridLayout;
    plugGrid->setHorizontalSpacing(24);
    plugGrid->setVerticalSpacing(10);
    int plugIdx = 0;
    auto wirePlugin = [&](QCheckBox *&box, const QString &label, const QString &name) {
        box = new QCheckBox(label);
        connect(box, &QCheckBox::clicked, this, [this, name](bool checked) {
            QString err;
            if (!m_client->setPluginEnabled(name, checked, &err)) m_bannerLabel->setText(err);
            else m_bannerLabel->setText(QStringLiteral("Plugin '%1' %2").arg(name, checked ? QStringLiteral("enabled") : QStringLiteral("disabled")));
        });
        plugGrid->addWidget(box, plugIdx / 2, plugIdx % 2);
        ++plugIdx;
    };
    wirePlugin(m_pluginClipboard, QStringLiteral("Clipboard Sync"), QStringLiteral("clipboard"));
    wirePlugin(m_pluginFiles, QStringLiteral("Wireless File Transfer"), QStringLiteral("file_transfer"));
    wirePlugin(m_pluginNotifs, QStringLiteral("Notifications Bridge"), QStringLiteral("notifications"));
    wirePlugin(m_pluginBattery, QStringLiteral("Battery && Device Status"), QStringLiteral("battery"));
    wirePlugin(m_pluginMedia, QStringLiteral("Media Continuity (MPRIS2)"), QStringLiteral("media"));
    wirePlugin(m_pluginBrowser, QStringLiteral("Browser Continuity (URLs)"), QStringLiteral("browser"));
    wirePlugin(m_pluginTelephony, QStringLiteral("Call && SMS Alerts"), QStringLiteral("telephony"));
    wirePlugin(m_pluginCamera, QStringLiteral("Phone as Webcam (CameraX)"), QStringLiteral("camera"));
    wirePlugin(m_pluginScreen, QStringLiteral("Screen Mirroring (MediaProjection)"), QStringLiteral("screen_mirror"));
    wirePlugin(m_pluginRemoteInput, QStringLiteral("Authorized Remote Input"), QStringLiteral("remote_input"));
    pv->addLayout(plugGrid);

    m_statusEnableCheck = new QCheckBox(QStringLiteral("Allow Device Status telemetry for selected peer"));
    pv->addWidget(m_statusEnableCheck);
    auto *saveRow = new QHBoxLayout;
    saveRow->addStretch(1);
    auto *savePermsBtn = new QPushButton(QStringLiteral("Save Per-Device Preferences"));
    savePermsBtn->setObjectName("PrimaryButton");
    savePermsBtn->setMinimumHeight(36);
    savePermsBtn->setMinimumWidth(220);
    connect(savePermsBtn, &QPushButton::clicked, this, &MainWindow::onSavePreferencesClicked);
    saveRow->addWidget(savePermsBtn);
    pv->addLayout(saveRow);
    layout->addWidget(plugBox);

    auto *aboutBox = new QGroupBox(QStringLiteral("About 404 Connect"));
    auto *abv = new QVBoxLayout(aboutBox);
    abv->setContentsMargins(16, 22, 16, 16);
    abv->setSpacing(6);
    auto *aboutLbl = new QLabel(QStringLiteral(
        "404 Connect v0.6.0 (Protocol v1) • D-Bus: org._404OS.Connect (/org/404OS/Connect)\n"
        "MPRIS2: org.mpris.MediaPlayer2._404Connect • Plasma 6 Tray, Dolphin & 404S Streaming\n"
        "Portable across Debian/Kali Linux (.deb) and 404OS / Arch Linux (PKGBUILD)."));
    aboutLbl->setObjectName("MutedLabel");
    aboutLbl->setWordWrap(true);
    abv->addWidget(aboutLbl);
    layout->addWidget(aboutBox);
    layout->addStretch(1);

    scroll->setWidget(page);
    return scroll;
}

void MainWindow::applyTheme() {
    if (m_darkTheme) {
        setStyleSheet(QStringLiteral(
            "QMainWindow, QWidget#ContentWrap, QStackedWidget#PageStack > QWidget, QScrollArea, QWidget#ScrollContent { background-color: #070B12; color: #F1F5F9; font-family: Inter, 'Segoe UI', sans-serif; font-size: 13px; }"
            "QLabel, QCheckBox, QRadioButton { background-color: transparent; color: #E2E8F0; }"
            "QFrame#Sidebar { background-color: #0B111C; border-right: 1px solid #1C293D; }"
            "QFrame#SidebarFooter { background-color: #0F1726; border: 1px solid #1E2C42; border-radius: 10px; }"
            "QLabel#BrandTitle { color: #22D3EE; font-size: 17px; font-weight: 700; letter-spacing: 1.8px; }"
            "QLabel#BrandSubtitle { color: #64748B; font-size: 11px; font-weight: 500; }"
            "QLabel#StatusBadge { background-color: #132133; border: 1px solid #294866; border-radius: 8px; padding: 7px 10px; color: #22D3EE; font-size: 12px; font-weight: 600; }"
            "QLabel#StatusBadge[status=\"connected\"] { background-color: #0B2620; border: 1px solid #10B981; color: #34D399; }"
            "QLabel#StatusBadge[status=\"offline\"] { background-color: #1F1815; border: 1px solid #B45309; color: #FBBF24; }"
            "QLabel#BannerInfo { background-color: #0D1522; border: 1px solid #1E2C42; border-left: 3px solid #22D3EE; border-radius: 8px; padding: 8px 14px; color: #CBD5E1; font-weight: 500; }"
            "QFrame#MetricCard { background-color: #0E1725; border: 1px solid #1E2C42; border-radius: 12px; }"
            "QLabel#CardTitle { color: #38BDF8; font-size: 11px; font-weight: 700; letter-spacing: 0.9px; }"
            "QLabel#CardValue { font-size: 16px; font-weight: 600; color: #F8FAFC; }"
            "QLabel#SectionSubLabel { color: #CBD5E1; font-size: 13px; }"
            "QLabel#MonospaceLabel { color: #CBD5E1; font-family: 'JetBrains Mono', monospace; font-size: 12px; }"
            "QLabel#MutedLabel { color: #94A3B8; font-size: 12px; }"
            "QLabel#MutedUpperLabel { color: #64748B; font-size: 10px; font-weight: 700; letter-spacing: 0.8px; }"
            "QLabel#PreviewCanvas { background-color: #090F19; border: 1px dashed #2A3C57; border-radius: 12px; color: #94A3B8; }"
            "QFrame#QrCard { background-color: #FFFFFF; border: 2px solid #22D3EE; border-radius: 12px; }"
            "QLabel#QrCanvas { background-color: #FFFFFF; color: #475569; font-size: 12px; font-weight: 600; border-radius: 8px; }"
            "QListWidget#NavList { background-color: transparent; border: none; outline: none; }"
            "QListWidget#NavList::item { padding: 9px 12px; border-radius: 8px; margin-bottom: 3px; color: #94A3B8; border-left: 3px solid transparent; }"
            "QListWidget#NavList::item:hover { background-color: #111B2B; color: #E2E8F0; }"
            "QListWidget#NavList::item:selected { background-color: #132539; color: #22D3EE; border-left: 3px solid #22D3EE; font-weight: 600; }"
            "QGroupBox { background-color: #0E1725; border: 1px solid #1E2C42; border-radius: 12px; margin-top: 10px; padding-top: 8px; font-size: 13px; font-weight: 600; color: #22D3EE; }"
            "QGroupBox::title { subcontrol-origin: margin; subcontrol-position: top left; left: 14px; top: 1px; padding: 0 6px; background-color: #070B12; }"
            "QPushButton { background-color: #131F31; border: 1px solid #253852; border-radius: 8px; padding: 7px 14px; color: #E2E8F0; font-weight: 600; }"
            "QPushButton:hover { background-color: #192940; border-color: #38BDF8; color: #FFFFFF; }"
            "QPushButton:pressed { background-color: #0F1928; }"
            "QPushButton:disabled { background-color: #0B121D; color: #475569; border-color: #182334; }"
            "QPushButton#PrimaryButton { background-color: #0891B2; border: 1px solid #22D3EE; color: #FFFFFF; }"
            "QPushButton#PrimaryButton:hover { background-color: #06B6D4; border-color: #67E8F9; }"
            "QPushButton#PrimaryButton:disabled { background-color: #0F2530; border-color: #1B3B4B; color: #547A8A; }"
            "QPushButton#DangerButton { background-color: #211217; border: 1px solid #7F1D1D; color: #F87171; }"
            "QPushButton#DangerButton:hover { background-color: #33161F; border-color: #EF4444; color: #FCA5A5; }"
            "QLineEdit, QSpinBox, QComboBox { background-color: #09101B; border: 1px solid #25364F; border-radius: 8px; padding: 6px 10px; color: #F1F5F9; selection-background-color: #0891B2; }"
            "QLineEdit:focus, QSpinBox:focus, QComboBox:focus { border-color: #22D3EE; }"
            "QComboBox::drop-down { border: none; width: 24px; }"
            "QComboBox QAbstractItemView { background-color: #0E1725; border: 1px solid #25364F; color: #F1F5F9; selection-background-color: #132539; selection-color: #22D3EE; }"
            "QTableWidget { background-color: #090F19; alternate-background-color: #0D1523; border: 1px solid #1E2C42; border-radius: 8px; color: #E2E8F0; }"
            "QTableWidget::item { padding: 6px 10px; border-bottom: 1px solid #131D2D; }"
            "QTableWidget::item:selected { background-color: #13293F; color: #22D3EE; }"
            "QHeaderView::section { background-color: #111B2B; color: #94A3B8; border: none; border-bottom: 1px solid #1E2C42; padding: 8px 10px; font-size: 12px; font-weight: 600; }"
            "QCheckBox { spacing: 10px; color: #E2E8F0; padding: 2px 0; }"
            "QCheckBox::indicator { width: 16px; height: 16px; border-radius: 4px; border: 1px solid #334866; background-color: #09101B; }"
            "QCheckBox::indicator:checked { background-color: #0891B2; border-color: #22D3EE; }"
            "QScrollBar:vertical { background: #070B12; width: 8px; margin: 4px 0; border-radius: 4px; }"
            "QScrollBar::handle:vertical { background: #23334B; min-height: 28px; border-radius: 4px; }"
            "QScrollBar::handle:vertical:hover { background: #38BDF8; }"
            "QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical { height: 0px; }"
        ));
    } else {
        setStyleSheet(QStringLiteral(
            "QMainWindow, QWidget#ContentWrap, QStackedWidget#PageStack > QWidget, QScrollArea, QWidget#ScrollContent { background-color: #F1F5F9; color: #0F172A; font-family: Inter, 'Segoe UI', sans-serif; font-size: 13px; }"
            "QLabel, QCheckBox, QRadioButton { background-color: transparent; color: #0F172A; }"
            "QFrame#Sidebar { background-color: #FFFFFF; border-right: 1px solid #DCE4F0; }"
            "QFrame#SidebarFooter { background-color: #F8FAFC; border: 1px solid #DCE4F0; border-radius: 10px; }"
            "QLabel#BrandTitle { color: #0284C7; font-size: 17px; font-weight: 700; letter-spacing: 1.8px; }"
            "QLabel#BrandSubtitle { color: #64748B; font-size: 11px; font-weight: 500; }"
            "QLabel#StatusBadge { background-color: #E0F2FE; border: 1px solid #7DD3FC; border-radius: 8px; padding: 7px 10px; color: #0369A1; font-size: 12px; font-weight: 600; }"
            "QLabel#StatusBadge[status=\"connected\"] { background-color: #DCFCE7; border: 1px solid #4ADE80; color: #15803D; }"
            "QLabel#StatusBadge[status=\"offline\"] { background-color: #FEF3C7; border: 1px solid #F59E0B; color: #B45309; }"
            "QLabel#BannerInfo { background-color: #FFFFFF; border: 1px solid #CBD5E1; border-left: 3px solid #0284C7; border-radius: 8px; padding: 8px 14px; color: #334155; font-weight: 500; }"
            "QFrame#MetricCard { background-color: #FFFFFF; border: 1px solid #DCE4F0; border-radius: 12px; }"
            "QLabel#CardTitle { color: #0284C7; font-size: 11px; font-weight: 700; letter-spacing: 0.9px; }"
            "QLabel#CardValue { font-size: 16px; font-weight: 600; color: #0F172A; }"
            "QLabel#SectionSubLabel { color: #334155; font-size: 13px; }"
            "QLabel#MonospaceLabel { color: #334155; font-family: 'JetBrains Mono', monospace; font-size: 12px; }"
            "QLabel#MutedLabel { color: #64748B; font-size: 12px; }"
            "QLabel#MutedUpperLabel { color: #64748B; font-size: 10px; font-weight: 700; letter-spacing: 0.8px; }"
            "QLabel#PreviewCanvas { background-color: #E2E8F0; border: 1px dashed #94A3B8; border-radius: 12px; color: #475569; }"
            "QFrame#QrCard { background-color: #FFFFFF; border: 2px solid #0284C7; border-radius: 12px; }"
            "QLabel#QrCanvas { background-color: #FFFFFF; color: #475569; font-size: 12px; font-weight: 600; border-radius: 8px; }"
            "QListWidget#NavList { background-color: transparent; border: none; outline: none; }"
            "QListWidget#NavList::item { padding: 9px 12px; border-radius: 8px; margin-bottom: 3px; color: #475569; border-left: 3px solid transparent; }"
            "QListWidget#NavList::item:hover { background-color: #F1F5F9; color: #0F172A; }"
            "QListWidget#NavList::item:selected { background-color: #E0F2FE; color: #0284C7; border-left: 3px solid #0284C7; font-weight: 600; }"
            "QGroupBox { background-color: #FFFFFF; border: 1px solid #DCE4F0; border-radius: 12px; margin-top: 10px; padding-top: 8px; font-size: 13px; font-weight: 600; color: #0284C7; }"
            "QGroupBox::title { subcontrol-origin: margin; subcontrol-position: top left; left: 14px; top: 1px; padding: 0 6px; background-color: #F1F5F9; }"
            "QPushButton { background-color: #FFFFFF; border: 1px solid #CBD5E1; border-radius: 8px; padding: 7px 14px; color: #0F172A; font-weight: 600; }"
            "QPushButton:hover { background-color: #F8FAFC; border-color: #0284C7; color: #0284C7; }"
            "QPushButton:disabled { color: #94A3B8; background-color: #F1F5F9; border-color: #E2E8F0; }"
            "QPushButton#PrimaryButton { background-color: #0284C7; border: 1px solid #0369A1; color: #FFFFFF; }"
            "QPushButton#PrimaryButton:hover { background-color: #0369A1; }"
            "QPushButton#PrimaryButton:disabled { background-color: #BAE6FD; border-color: #7DD3FC; color: #FFFFFF; }"
            "QPushButton#DangerButton { background-color: #FEF2F2; border: 1px solid #FCA5A5; color: #B91C1C; }"
            "QPushButton#DangerButton:hover { background-color: #FEE2E2; border-color: #EF4444; }"
            "QLineEdit, QSpinBox, QComboBox { background-color: #FFFFFF; border: 1px solid #CBD5E1; border-radius: 8px; padding: 6px 10px; color: #0F172A; selection-background-color: #0284C7; }"
            "QLineEdit:focus, QSpinBox:focus, QComboBox:focus { border-color: #0284C7; }"
            "QComboBox::drop-down { border: none; width: 24px; }"
            "QComboBox QAbstractItemView { background-color: #FFFFFF; border: 1px solid #CBD5E1; color: #0F172A; selection-background-color: #E0F2FE; selection-color: #0284C7; }"
            "QTableWidget { background-color: #FFFFFF; alternate-background-color: #F8FAFC; border: 1px solid #DCE4F0; border-radius: 8px; color: #0F172A; }"
            "QTableWidget::item { padding: 6px 10px; border-bottom: 1px solid #F1F5F9; }"
            "QTableWidget::item:selected { background-color: #E0F2FE; color: #0284C7; }"
            "QHeaderView::section { background-color: #F8FAFC; color: #475569; border: none; border-bottom: 1px solid #DCE4F0; padding: 8px 10px; font-size: 12px; font-weight: 600; }"
            "QCheckBox { spacing: 10px; color: #0F172A; padding: 2px 0; }"
            "QCheckBox::indicator { width: 16px; height: 16px; border-radius: 4px; border: 1px solid #94A3B8; background-color: #FFFFFF; }"
            "QCheckBox::indicator:checked { background-color: #0284C7; border-color: #0369A1; }"
            "QScrollBar:vertical { background: #F1F5F9; width: 8px; margin: 4px 0; border-radius: 4px; }"
            "QScrollBar::handle:vertical { background: #CBD5E1; min-height: 28px; border-radius: 4px; }"
            "QScrollBar::handle:vertical:hover { background: #0284C7; }"
            "QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical { height: 0px; }"
        ));
    }
}

void MainWindow::refreshAll() {
    auto updateBadgeState = [this](const QString &state) {
        if (m_daemonBadge->property("status").toString() != state) {
            m_daemonBadge->setProperty("status", state);
            m_daemonBadge->style()->unpolish(m_daemonBadge);
            m_daemonBadge->style()->polish(m_daemonBadge);
        }
    };
    if (!m_client->isDaemonAvailable()) {
        updateBadgeState(QStringLiteral("offline"));
        m_daemonBadge->setText(QStringLiteral("Daemon Offline"));
        m_bannerLabel->setText(QStringLiteral("404-connectd not registered on session D-Bus (%1)").arg(m_client->serviceName()));
        return;
    }

    ConnectionStatus st;
    QString err;
    if (m_client->getConnectionStatus(st, &err)) {
        updateBadgeState(st.connectedDevices > 0 ? QStringLiteral("connected") : QStringLiteral("online"));
        m_daemonBadge->setText(QStringLiteral("Online • %1 connected").arg(st.connectedDevices));
        m_localNodeLabel->setText(QStringLiteral("%1 (%2) • TCP %3 / UDP %4 • Paired: %5")
            .arg(st.deviceName, st.deviceId.left(12)).arg(st.tcpPort).arg(st.udpPort).arg(st.pairedDevices));
        m_diagSummaryLabel->setText(QStringLiteral("Service: %1\nDevice ID: %2\nFingerprint: %3\nPorts: TCP %4, UDP %5\nEnabled Plugins: %6")
            .arg(m_client->serviceName(), st.deviceId, st.certFingerprint).arg(st.tcpPort).arg(st.udpPort).arg(st.enabledPlugins.join(QStringLiteral(", "))));
        m_securityIdentityLabel->setText(QStringLiteral("Device ID: %1\nmTLS Certificate SHA-256: %2").arg(st.deviceId, st.certFingerprint));
        if (m_qrOutput && m_qrOutput->text().isEmpty()) {
            const QString autoUri = m_client->createPairingQr();
            if (!autoUri.isEmpty()) {
                updateQrDisplay(autoUri);
            }
        }
    }

    const auto devices = m_client->getDevices();
    populateDeviceSelector(devices);
    m_devicesTable->setRowCount(devices.size());
    for (int i = 0; i < devices.size(); ++i) {
        const auto &d = devices[i];
        m_devicesTable->setItem(i, 0, new QTableWidgetItem(d.deviceName));
        m_devicesTable->setItem(i, 1, new QTableWidgetItem(d.deviceId));
        m_devicesTable->setItem(i, 2, new QTableWidgetItem(d.deviceType));
        m_devicesTable->setItem(i, 3, new QTableWidgetItem(d.connectionState));
        m_devicesTable->setItem(i, 4, new QTableWidgetItem(d.paired ? QStringLiteral("Yes") : QStringLiteral("No")));
    }

    for (const auto &p : m_client->listPlugins()) {
        if (p.name == QStringLiteral("clipboard")) m_pluginClipboard->setChecked(p.enabled);
        if (p.name == QStringLiteral("file_transfer")) m_pluginFiles->setChecked(p.enabled);
        if (p.name == QStringLiteral("notifications")) m_pluginNotifs->setChecked(p.enabled);
        if (p.name == QStringLiteral("battery")) m_pluginBattery->setChecked(p.enabled);
        if (p.name == QStringLiteral("media")) m_pluginMedia->setChecked(p.enabled);
        if (p.name == QStringLiteral("browser")) m_pluginBrowser->setChecked(p.enabled);
        if (p.name == QStringLiteral("telephony")) m_pluginTelephony->setChecked(p.enabled);
        if (p.name == QStringLiteral("camera")) m_pluginCamera->setChecked(p.enabled);
        if (p.name == QStringLiteral("screen_mirror")) m_pluginScreen->setChecked(p.enabled);
        if (p.name == QStringLiteral("remote_input")) m_pluginRemoteInput->setChecked(p.enabled);
    }

    const auto statuses = m_client->listDeviceStatuses();
    if (!statuses.isEmpty()) {
        const auto &s = statuses.first();
        onDeviceStatusUpdated(s.deviceId, s.online, s.batteryPercent, s.charging, s.deviceModel, s.lastSyncUnix, s.wifiConnected, s.signalStrengthDbm);
    }

    const auto transfers = m_client->listTransfers(100);
    m_transfersTable->setRowCount(transfers.size());
    for (int i = 0; i < transfers.size(); ++i) {
        const auto &t = transfers[i];
        m_transfersTable->setItem(i, 0, new QTableWidgetItem(t.fileName));
        m_transfersTable->setItem(i, 1, new QTableWidgetItem(t.direction));
        m_transfersTable->setItem(i, 2, new QTableWidgetItem(QStringLiteral("%1 / %2 B").arg(t.bytesTransferred).arg(t.fileSize)));
        m_transfersTable->setItem(i, 3, new QTableWidgetItem(t.state));
        m_transfersTable->setItem(i, 4, new QTableWidgetItem(t.verified ? QStringLiteral("Verified") : t.expectedSha256.left(12)));
        m_transfersTable->setItem(i, 5, new QTableWidgetItem(t.transferId));
    }

    bool histEn = false;
    if (m_client->getClipboardHistoryEnabled(histEn)) {
        m_clipHistoryOptInCheck->setChecked(histEn);
    }
    const auto clipHist = m_client->listClipboardHistory();
    m_clipHistoryTable->setRowCount(clipHist.size());
    for (int i = 0; i < clipHist.size(); ++i) {
        m_clipHistoryTable->setItem(i, 0, new QTableWidgetItem(clipHist[i].direction));
        m_clipHistoryTable->setItem(i, 1, new QTableWidgetItem(clipHist[i].text.left(100)));
        m_clipHistoryTable->setItem(i, 2, new QTableWidgetItem(formatUnixTime(clipHist[i].timestampUnix)));
    }

    const auto notifs = m_client->listNotifications(100);
    m_notificationsTable->setRowCount(notifs.size());
    for (int i = 0; i < notifs.size(); ++i) {
        const auto &n = notifs[i];
        m_notificationsTable->setItem(i, 0, new QTableWidgetItem(n.appName));
        m_notificationsTable->setItem(i, 1, new QTableWidgetItem(n.title));
        m_notificationsTable->setItem(i, 2, new QTableWidgetItem(n.privacyRedacted ? QStringLiteral("[Redacted]") : n.bodyPreview));
        m_notificationsTable->setItem(i, 3, new QTableWidgetItem(n.dismissed ? QStringLiteral("Dismissed") : QStringLiteral("Active")));
        m_notificationsTable->setItem(i, 4, new QTableWidgetItem(n.deviceId));
        m_notificationsTable->setItem(i, 5, new QTableWidgetItem(n.notificationId));
    }

    const auto tele = m_client->listTelephonyEvents(50);
    m_telephonyTable->setRowCount(tele.size());
    for (int i = 0; i < tele.size(); ++i) {
        m_telephonyTable->setItem(i, 0, new QTableWidgetItem(tele[i].kind));
        m_telephonyTable->setItem(i, 1, new QTableWidgetItem(tele[i].title));
        m_telephonyTable->setItem(i, 2, new QTableWidgetItem(tele[i].privacyRedacted ? QStringLiteral("[Redacted]") : tele[i].body));
        m_telephonyTable->setItem(i, 3, new QTableWidgetItem(formatUnixTime(tele[i].timestampUnix)));
    }

    const auto urls = m_client->listSharedUrls(50);
    m_urlsTable->setRowCount(urls.size());
    for (int i = 0; i < urls.size(); ++i) {
        m_urlsTable->setItem(i, 0, new QTableWidgetItem(urls[i].direction));
        m_urlsTable->setItem(i, 1, new QTableWidgetItem(urls[i].title));
        m_urlsTable->setItem(i, 2, new QTableWidgetItem(urls[i].url));
        m_urlsTable->setItem(i, 3, new QTableWidgetItem(formatUnixTime(urls[i].timestampUnix)));
    }

    CameraProbeInfo camProbe;
    if (m_client->probeVirtualCamera(camProbe)) {
        m_camProbeLabel->setText(QStringLiteral("PipeWire: %1 • V4L2 nodes: %2")
            .arg(camProbe.pipewireAvailable ? QStringLiteral("Detected") : QStringLiteral("Not detected"),
                 camProbe.v4l2Devices.isEmpty() ? QStringLiteral("None (preview inside 404 Connect)") : camProbe.v4l2Devices.join(QStringLiteral(", "))));
    }

    const auto streams = m_client->listStreamingSessions();
    m_overviewActivityLabel->setText(QStringLiteral(
        "Transfers: %1  •  Mirrored Notifications: %2  •  Shared URLs: %3  •  Active 404S Streams: %4")
        .arg(transfers.size()).arg(notifs.size()).arg(urls.size()).arg(streams.size()));

    const auto events = m_client->listSyncEvents(100);
    m_eventsTable->setRowCount(events.size());
    for (int i = 0; i < events.size(); ++i) {
        const auto &e = events[i];
        m_eventsTable->setItem(i, 0, new QTableWidgetItem(e.eventType));
        m_eventsTable->setItem(i, 1, new QTableWidgetItem(e.direction));
        m_eventsTable->setItem(i, 2, new QTableWidgetItem(e.status));
        m_eventsTable->setItem(i, 3, new QTableWidgetItem(e.summary));
        m_eventsTable->setItem(i, 4, new QTableWidgetItem(formatUnixTime(e.timestampUnix)));
    }

    if (!selectedDeviceId().isEmpty()) {
        MediaStateInfo media;
        MediaVolumeInfo vol;
        if (m_client->getMediaState(selectedDeviceId(), media)) {
            m_client->getMediaVolumeState(selectedDeviceId(), vol);
            updateMediaWidgets(media, vol);
        }
        RemoteInputStateInfo ri;
        if (m_client->getRemoteInputState(selectedDeviceId(), ri)) {
            updateRemoteInputUi(ri);
        }
    }
    loadPreferencesForSelection();
}

void MainWindow::populateDeviceSelector(const QVector<DeviceInfo> &devices) {
    QString current = selectedDeviceId();
    m_deviceSelector->blockSignals(true);
    m_deviceSelector->clear();
    m_deviceSelector->addItem(QStringLiteral("Global Defaults"), QString());
    for (const auto &d : devices) {
        m_deviceSelector->addItem(QStringLiteral("%1 (%2)").arg(d.deviceName, d.connectionState), d.deviceId);
    }
    int idx = m_deviceSelector->findData(current);
    if (idx >= 0) m_deviceSelector->setCurrentIndex(idx);
    else if (devices.size() == 1) m_deviceSelector->setCurrentIndex(1);
    m_deviceSelector->blockSignals(false);
    m_selectedDeviceId = m_deviceSelector->currentData().toString();
}

void MainWindow::loadPreferencesForSelection() {
    SyncPreferencesInfo prefs;
    if (!m_client->getSyncPreferences(selectedDeviceId(), prefs)) return;
    m_clipEnableCheck->setChecked(prefs.clipboardEnabled);
    m_clipMaxBytesSpin->setValue(static_cast<int>(prefs.clipboardMaxBytes));
    m_ftEnableCheck->setChecked(prefs.fileTransferEnabled);
    m_ftAutoAcceptCheck->setChecked(prefs.autoAcceptFiles);
    m_downloadDirEdit->setText(prefs.downloadDir);
    m_notifEnableCheck->setChecked(prefs.notificationsEnabled);
    m_notifBodyCheck->setChecked(prefs.notificationShowBody);
    m_notifDismissCheck->setChecked(prefs.notificationSyncDismiss);
    m_blockedPkgsEdit->setText(prefs.blockedPackages.join(QStringLiteral(", ")));
    m_statusEnableCheck->setChecked(prefs.deviceStatusEnabled);
}

void MainWindow::onLocalClipboardChanged() {
    if (!m_systemClipboardEnabled || !QGuiApplication::clipboard()) return;
    const QString text = QGuiApplication::clipboard()->text();
    if (text.isEmpty() || text == m_lastRemoteClipboardText) return;
    m_client->pushClipboard(selectedDeviceId(), text);
}

void MainWindow::onRemoteClipboardUpdated(const QString &, const QString &, const QString &text, const QString &, const QString &) {
    m_lastRemoteClipboardText = text;
    m_clipLatestLabel->setText(QStringLiteral("Latest synced clipboard: %1").arg(text.left(120)));
    if (m_systemClipboardEnabled && QGuiApplication::clipboard()) {
        QGuiApplication::clipboard()->setText(text);
    }
}

void MainWindow::onTransferProgress(const QString &, const QString &, quint64, quint64, const QString &) {
    refreshAll();
}

void MainWindow::onDeviceStatusUpdated(const QString &deviceId, bool online, qint32 batteryPercent, bool charging, const QString &model, qint64 lastSyncUnix, bool wifiConnected, qint32 signalDbm) {
    m_phoneSummaryLabel->setText(QStringLiteral("%1 (%2)").arg(model.isEmpty() ? deviceId.left(12) : model, online ? QStringLiteral("Online") : QStringLiteral("Offline")));
    m_batteryLabel->setText(batteryPercent >= 0
        ? QStringLiteral("%1%%2").arg(batteryPercent).arg(charging ? QStringLiteral(" (Charging)") : QString())
        : QStringLiteral("Unknown"));
    m_networkLabel->setText(wifiConnected ? QStringLiteral("Wi-Fi (%1 dBm)").arg(signalDbm) : QStringLiteral("LAN mTLS"));
    m_lastSyncLabel->setText(formatUnixTime(lastSyncUnix));
}

void MainWindow::onMediaStateUpdated(const MediaStateInfo &state) {
    if (state.deviceId == selectedDeviceId()) {
        MediaVolumeInfo vol;
        m_client->getMediaVolumeState(selectedDeviceId(), vol);
        updateMediaWidgets(state, vol);
    }
}

void MainWindow::updateMediaWidgets(const MediaStateInfo &state, const MediaVolumeInfo &vol) {
    const bool anyCtrl = state.supported && (state.canPlay || state.canPause || state.canNext || state.canPrevious);
    m_mediaCurrentlyPlaying = (state.playbackState == QStringLiteral("playing"));
    if (anyCtrl) {
        m_mediaTrackLabel->setText(QStringLiteral("%1 — %2 (%3)").arg(
            state.title.isEmpty() ? QStringLiteral("Active Media") : state.title,
            state.artist.isEmpty() ? state.playerName : state.artist,
            state.playbackState));
    } else {
        m_mediaTrackLabel->setText(QStringLiteral("No active supported Android media session"));
    }
    m_mediaPrevBtn->setEnabled(anyCtrl && state.canPrevious);
    m_mediaNextBtn->setEnabled(anyCtrl && state.canNext);
    m_mediaPlayPauseBtn->setText(m_mediaCurrentlyPlaying ? QStringLiteral("Pause") : QStringLiteral("Play"));
    m_mediaPlayPauseBtn->setEnabled(anyCtrl && (m_mediaCurrentlyPlaying ? state.canPause : state.canPlay));
    m_mediaVolDownBtn->setEnabled(vol.canAdjustVolume);
    m_mediaVolUpBtn->setEnabled(vol.canAdjustVolume);
    m_mediaVolumeLabel->setText(vol.canAdjustVolume && vol.volumePercent >= 0
        ? QStringLiteral("Volume: %1%").arg(vol.volumePercent)
        : QStringLiteral("Volume: %1").arg(vol.canAdjustVolume ? QStringLiteral("Supported") : QStringLiteral("Unavailable")));
}

void MainWindow::onUrlReceived(const QString &, const QString &, const QString &url, const QString &title, bool) {
    m_bannerLabel->setText(QStringLiteral("Received link from Android: %1").arg(url));
    refreshAll();
    const auto choice = QMessageBox::question(
        this,
        QStringLiteral("Confirm Shared URL"),
        QStringLiteral("Open link shared by Android?\n\n%1\n%2").arg(title, url),
        QMessageBox::Open | QMessageBox::Ignore);
    if (choice == QMessageBox::Open) {
        QDesktopServices::openUrl(QUrl::fromUserInput(url));
    }
}

void MainWindow::onTelephonyReceived(const QString &, const QString &, const QString &kind, const QString &title, const QString &, bool, qint64) {
    if (!m_quietMode) {
        m_bannerLabel->setText(QStringLiteral("Android %1 event: %2").arg(kind.toUpper(), title));
    }
    refreshAll();
}

void MainWindow::onStreamFrameReady(const QString &streamId, const QString &, const QString &kind, quint64 seq, quint16 width, quint16 height, quint64 latencyMs, double measuredFps) {
    StreamFrameInfo frame;
    if (!m_client->getLatestStreamFrame(streamId, frame)) return;
    if (kind == QStringLiteral("camera")) {
        m_activeCameraStreamId = streamId;
        m_camStatsLabel->setText(QStringLiteral("Webcam: %1x%2 • Frame #%3 • %4 fps • %5 ms latency")
            .arg(width).arg(height).arg(seq).arg(measuredFps, 0, 'f', 1).arg(latencyMs));
        renderStreamPreview(m_camPreviewLabel, frame.jpegBytes, QStringLiteral("Webcam Frame #%1").arg(seq));
    } else {
        m_activeScreenStreamId = streamId;
        m_mirrorStatsLabel->setText(QStringLiteral("Mirror: %1x%2 • Frame #%3 • %4 fps • %5 ms latency")
            .arg(width).arg(height).arg(seq).arg(measuredFps, 0, 'f', 1).arg(latencyMs));
        renderStreamPreview(m_mirrorPreviewLabel, frame.jpegBytes, QStringLiteral("Screen Frame #%1").arg(seq));
        if (m_mirrorFullscreenLabel && m_mirrorFullscreenWindow && m_mirrorFullscreenWindow->isVisible()) {
            renderStreamPreview(m_mirrorFullscreenLabel, frame.jpegBytes, QStringLiteral("Screen Frame #%1").arg(seq));
        }
    }
}

void MainWindow::onStreamingStopped(const QString &streamId, const QString &, const QString &kind, const QString &reason) {
    if (kind == QStringLiteral("camera") && m_activeCameraStreamId == streamId) {
        m_activeCameraStreamId.clear();
        m_camStatsLabel->setText(QStringLiteral("Webcam stopped: %1").arg(reason));
    } else if (kind == QStringLiteral("screen") && m_activeScreenStreamId == streamId) {
        m_activeScreenStreamId.clear();
        m_mirrorStatsLabel->setText(QStringLiteral("Screen mirror stopped: %1").arg(reason));
    }
}

void MainWindow::renderStreamPreview(QLabel *label, const QByteArray &jpegBytes, const QString &fallbackText) {
    if (!label) return;
    QImage img = QImage::fromData(jpegBytes, "JPEG");
    if (!img.isNull()) {
        label->setPixmap(QPixmap::fromImage(img).scaled(label->size(), Qt::KeepAspectRatio, Qt::SmoothTransformation));
    } else {
        label->setText(fallbackText);
    }
}

void MainWindow::onRemoteInputStateChanged(const QString &sessionId, const QString &deviceId, bool active, qint64 expiresAtUnix, const QString &reason) {
    if (deviceId != selectedDeviceId()) return;
    updateRemoteInputUi(RemoteInputStateInfo{sessionId, deviceId, active, expiresAtUnix, reason});
}

void MainWindow::updateRemoteInputUi(const RemoteInputStateInfo &state) {
    m_activeRemoteInputSessionId = state.active ? state.sessionId : QString();
    m_remoteInputStatusLabel->setText(state.active
        ? QStringLiteral("Remote Input Active until %1 (%2)").arg(formatUnixTime(state.expiresAtUnix), state.reason)
        : QStringLiteral("Remote Input Inactive (%1)").arg(state.reason));
    for (auto *b : {m_remoteTapCenterBtn, m_remoteBackBtn, m_remoteHomeBtn, m_remoteRecentsBtn, m_remoteStopBtn}) {
        b->setEnabled(state.active);
    }
}

void MainWindow::onDiscoverClicked() {
    QString err;
    if (!m_client->discoverDevices(&err)) m_bannerLabel->setText(err);
    else m_bannerLabel->setText(QStringLiteral("LAN discovery probe triggered"));
}

void MainWindow::updateQrDisplay(const QString &uri) {
    if (m_qrOutput) {
        m_qrOutput->setText(uri);
    }
    if (m_qrImageLabel) {
        const QImage qrImg = QrCode::renderToImage(uri, 200, 4);
        if (!qrImg.isNull()) {
            const QPixmap px = QPixmap::fromImage(qrImg).scaled(
                m_qrImageLabel->size().boundedTo(QSize(200, 200)),
                Qt::KeepAspectRatio,
                Qt::FastTransformation
            );
            m_qrImageLabel->setPixmap(px);
        } else {
            m_qrImageLabel->setText(QStringLiteral("QR encoding failed"));
        }
    }
}

void MainWindow::onCreateQrClicked() {
    QString err;
    const QString uri = m_client->createPairingQr(&err);
    if (uri.isEmpty()) m_bannerLabel->setText(err);
    else {
        updateQrDisplay(uri);
        m_bannerLabel->setText(QStringLiteral("Generated scannable pairing QR & URI"));
    }
}

void MainWindow::onCopyQrUriClicked() {
    if (!m_qrOutput || m_qrOutput->text().isEmpty()) {
        onCreateQrClicked();
    }
    if (m_qrOutput && !m_qrOutput->text().isEmpty() && QGuiApplication::clipboard()) {
        QGuiApplication::clipboard()->setText(m_qrOutput->text());
        m_bannerLabel->setText(QStringLiteral("Copied pairing URI to clipboard"));
    }
}

void MainWindow::onPairSelectedClicked() {
    int row = m_devicesTable->currentRow();
    QString devId = row >= 0 ? m_devicesTable->item(row, 1)->text() : selectedDeviceId();
    if (devId.isEmpty()) {
        m_bannerLabel->setText(QStringLiteral("Select a device row first"));
        return;
    }
    QString err;
    const QString code = m_client->pairDevice(devId, m_pairCodeInput->text().trimmed(), &err);
    m_bannerLabel->setText(code.isEmpty() ? err : QStringLiteral("Pairing code: %1").arg(code));
    refreshAll();
}

void MainWindow::onUnpairSelectedClicked() {
    int row = m_devicesTable->currentRow();
    QString devId = row >= 0 ? m_devicesTable->item(row, 1)->text() : selectedDeviceId();
    if (devId.isEmpty()) return;
    QString err;
    if (!m_client->unpairDevice(devId, &err)) m_bannerLabel->setText(err);
    else m_bannerLabel->setText(QStringLiteral("Revoked device %1").arg(devId));
    refreshAll();
}

void MainWindow::onConnectSelectedClicked() {
    int row = m_devicesTable->currentRow();
    QString devId = row >= 0 ? m_devicesTable->item(row, 1)->text() : selectedDeviceId();
    if (devId.isEmpty()) return;
    QString err;
    if (!m_client->connectDevice(devId, &err)) m_bannerLabel->setText(err);
    else m_bannerLabel->setText(QStringLiteral("Connecting to %1").arg(devId));
    refreshAll();
}

void MainWindow::onDisconnectSelectedClicked() {
    int row = m_devicesTable->currentRow();
    QString devId = row >= 0 ? m_devicesTable->item(row, 1)->text() : selectedDeviceId();
    if (devId.isEmpty()) return;
    QString err;
    if (!m_client->disconnectDevice(devId, &err)) m_bannerLabel->setText(err);
    else m_bannerLabel->setText(QStringLiteral("Disconnected %1").arg(devId));
    refreshAll();
}

void MainWindow::onRenameSelectedClicked() {
    int row = m_devicesTable->currentRow();
    QString devId = row >= 0 ? m_devicesTable->item(row, 1)->text() : selectedDeviceId();
    if (devId.isEmpty()) return;
    QString err;
    if (!m_client->renameDevice(devId, m_renameInput->text().trimmed(), &err)) m_bannerLabel->setText(err);
    else {
        m_bannerLabel->setText(QStringLiteral("Renamed device cleanly"));
        m_renameInput->clear();
    }
    refreshAll();
}

void MainWindow::onMediaActionClicked(const QString &action) {
    if (selectedDeviceId().isEmpty()) return;
    QString err;
    if (!m_client->sendMediaControl(selectedDeviceId(), action, &err)) m_bannerLabel->setText(err);
}

void MainWindow::onPushClipboardClicked() {
    QString err;
    const QString eid = m_client->pushClipboard(selectedDeviceId(), m_clipDraftEdit->text(), &err);
    m_bannerLabel->setText(eid.isEmpty() ? err : QStringLiteral("Pushed clipboard (%1)").arg(eid));
    refreshAll();
}

void MainWindow::onRequestClipboardClicked() {
    QString err;
    if (!m_client->requestClipboardSync(selectedDeviceId(), &err)) m_bannerLabel->setText(err);
    else m_bannerLabel->setText(QStringLiteral("Requested clipboard sync from peer"));
}

void MainWindow::onClearClipboardHistoryClicked() {
    m_client->clearClipboardHistory();
    refreshAll();
}

void MainWindow::onSendFilesClicked() {
    QString devId = selectedDeviceId();
    if (devId.isEmpty()) {
        m_bannerLabel->setText(QStringLiteral("Select a connected peer device first"));
        return;
    }
    const QStringList paths = QFileDialog::getOpenFileNames(this, QStringLiteral("Select Files to Send"));
    if (paths.isEmpty()) return;
    QString err;
    const QStringList ids = m_client->sendFiles(devId, paths, &err);
    m_bannerLabel->setText(ids.isEmpty() ? err : QStringLiteral("Queued %1 transfer(s)").arg(ids.size()));
    refreshAll();
}

void MainWindow::onRetryTransferClicked() {
    int row = m_transfersTable->currentRow();
    if (row < 0) return;
    QString err;
    if (!m_client->resumeTransfer(m_transfersTable->item(row, 5)->text(), &err)) m_bannerLabel->setText(err);
    refreshAll();
}

void MainWindow::onBrowseDownloadDirClicked() {
    const QString dir = QFileDialog::getExistingDirectory(this, QStringLiteral("Select Download Directory"), m_downloadDirEdit->text());
    if (!dir.isEmpty()) m_downloadDirEdit->setText(dir);
}

void MainWindow::onSavePreferencesClicked() {
    SyncPreferencesInfo p;
    p.deviceId = selectedDeviceId();
    p.clipboardEnabled = m_clipEnableCheck->isChecked();
    p.clipboardMaxBytes = static_cast<quint32>(m_clipMaxBytesSpin->value());
    p.fileTransferEnabled = m_ftEnableCheck->isChecked();
    p.downloadDir = m_downloadDirEdit->text().trimmed();
    p.autoAcceptFiles = m_ftAutoAcceptCheck->isChecked();
    p.notificationsEnabled = m_notifEnableCheck->isChecked();
    p.notificationShowBody = m_notifBodyCheck->isChecked();
    p.notificationSyncDismiss = m_notifDismissCheck->isChecked();
    for (const QString &pkg : m_blockedPkgsEdit->text().split(',', Qt::SkipEmptyParts)) {
        const QString trimmed = pkg.trimmed();
        if (!trimmed.isEmpty()) p.blockedPackages.append(trimmed);
    }
    p.deviceStatusEnabled = m_statusEnableCheck->isChecked();

    QString err;
    if (!m_client->setSyncPreferences(p, &err)) m_bannerLabel->setText(err);
    else m_bannerLabel->setText(QStringLiteral("Synchronization preferences saved"));
}

void MainWindow::onRefreshStatusClicked() {
    if (!selectedDeviceId().isEmpty()) {
        QString err;
        if (!m_client->requestDeviceStatus(selectedDeviceId(), &err)) m_bannerLabel->setText(err);
    }
    refreshAll();
}

void MainWindow::onPauseTransferClicked() {
    int row = m_transfersTable->currentRow();
    if (row >= 0) m_client->pauseTransfer(m_transfersTable->item(row, 5)->text());
    refreshAll();
}

void MainWindow::onResumeTransferClicked() {
    int row = m_transfersTable->currentRow();
    if (row >= 0) m_client->resumeTransfer(m_transfersTable->item(row, 5)->text());
    refreshAll();
}

void MainWindow::onCancelTransferClicked() {
    int row = m_transfersTable->currentRow();
    if (row >= 0) m_client->cancelTransfer(m_transfersTable->item(row, 5)->text(), QStringLiteral("cancelled by desktop user"));
    refreshAll();
}

void MainWindow::onDismissNotificationClicked() {
    int row = m_notificationsTable->currentRow();
    if (row >= 0) m_client->dismissNotification(m_notificationsTable->item(row, 4)->text(), m_notificationsTable->item(row, 5)->text());
    refreshAll();
}

void MainWindow::onShareUrlClicked() {
    const QString devId = selectedDeviceId();
    if (devId.isEmpty()) {
        m_bannerLabel->setText(QStringLiteral("Select a peer first"));
        return;
    }
    QString err;
    const QString eid = m_client->shareUrl(devId, m_urlInputEdit->text(), m_urlTitleEdit->text(), &err);
    if (eid.isEmpty()) m_bannerLabel->setText(err);
    else {
        m_bannerLabel->setText(QStringLiteral("Shared URL (%1)").arg(eid));
        m_urlInputEdit->clear();
        m_urlTitleEdit->clear();
        refreshAll();
    }
}

void MainWindow::onOpenSelectedUrlClicked() {
    int row = m_urlsTable->currentRow();
    if (row < 0) return;
    const QString url = m_urlsTable->item(row, 2)->text();
    const auto choice = QMessageBox::question(
        this, QStringLiteral("Confirm Opening Link"),
        QStringLiteral("Open %1 in your default browser?").arg(url),
        QMessageBox::Open | QMessageBox::Cancel);
    if (choice == QMessageBox::Open) QDesktopServices::openUrl(QUrl::fromUserInput(url));
}

void MainWindow::onStartCameraClicked() {
    const QString devId = selectedDeviceId();
    if (devId.isEmpty()) return;
    const auto parts = m_camResCombo->currentText().split('x');
    quint16 w = parts.value(0).toUShort();
    quint16 h = parts.value(1).toUShort();
    QString err;
    const QString sid = m_client->startCameraStream(devId, m_camFacingCombo->currentText(), w, h, static_cast<quint8>(m_camFpsSpin->value()), 75, &err);
    if (sid.isEmpty()) m_bannerLabel->setText(err);
    else {
        m_activeCameraStreamId = sid;
        m_camStatsLabel->setText(QStringLiteral("Requested camera stream (%1) — awaiting Android consent...").arg(sid.left(8)));
    }
}

void MainWindow::onStopCameraClicked() {
    if (selectedDeviceId().isEmpty() || m_activeCameraStreamId.isEmpty()) return;
    m_client->stopCameraStream(selectedDeviceId(), m_activeCameraStreamId);
    m_activeCameraStreamId.clear();
    m_camStatsLabel->setText(QStringLiteral("Webcam status: Stopped"));
}

void MainWindow::onStartMirrorClicked() {
    const QString devId = selectedDeviceId();
    if (devId.isEmpty()) return;
    const auto parts = m_mirrorResCombo->currentText().split('x');
    quint16 w = parts.value(0).toUShort();
    quint16 h = parts.value(1).toUShort();
    QString err;
    const QString sid = m_client->startScreenMirror(devId, w, h, static_cast<quint8>(m_mirrorFpsSpin->value()), static_cast<quint8>(m_mirrorQualitySpin->value()), &err);
    if (sid.isEmpty()) m_bannerLabel->setText(err);
    else {
        m_activeScreenStreamId = sid;
        m_mirrorStatsLabel->setText(QStringLiteral("Requested screen mirror (%1) — awaiting MediaProjection consent...").arg(sid.left(8)));
    }
}

void MainWindow::onStopMirrorClicked() {
    if (selectedDeviceId().isEmpty() || m_activeScreenStreamId.isEmpty()) return;
    m_client->stopScreenMirror(selectedDeviceId(), m_activeScreenStreamId);
    m_activeScreenStreamId.clear();
    m_mirrorStatsLabel->setText(QStringLiteral("Screen mirror status: Stopped"));
}

void MainWindow::onToggleMirrorFullscreenClicked() {
    if (!m_mirrorFullscreenWindow) {
        m_mirrorFullscreenWindow = new QWidget(nullptr, Qt::Window);
        m_mirrorFullscreenWindow->setWindowTitle(QStringLiteral("404 Connect — Android Screen Mirror (Full-Screen)"));
        auto *l = new QVBoxLayout(m_mirrorFullscreenWindow);
        m_mirrorFullscreenLabel = new QLabel(QStringLiteral("Waiting for mirrored screen frames..."));
        m_mirrorFullscreenLabel->setAlignment(Qt::AlignCenter);
        m_mirrorFullscreenLabel->setStyleSheet(QStringLiteral("background-color: #000000; color: #00E5FF;"));
        l->addWidget(m_mirrorFullscreenLabel, 1);
        auto *exitBtn = new QPushButton(QStringLiteral("Exit Full-Screen"));
        connect(exitBtn, &QPushButton::clicked, m_mirrorFullscreenWindow, &QWidget::close);
        l->addWidget(exitBtn);
    }
    if (m_mirrorFullscreenWindow->isVisible()) {
        m_mirrorFullscreenWindow->close();
    } else {
        m_mirrorFullscreenWindow->showFullScreen();
    }
}

void MainWindow::onRequestRemoteInputClicked() {
    const QString devId = selectedDeviceId();
    if (devId.isEmpty()) return;
    QString err;
    const QString sid = m_client->requestRemoteInput(devId, QStringLiteral("404 Connect desktop remote input"), 120, &err);
    if (sid.isEmpty()) m_bannerLabel->setText(err);
    else m_remoteInputStatusLabel->setText(QStringLiteral("Consent requested on Android (%1)...").arg(sid.left(8)));
}

void MainWindow::onStopRemoteInputClicked() {
    if (selectedDeviceId().isEmpty() || m_activeRemoteInputSessionId.isEmpty()) return;
    m_client->stopRemoteInput(selectedDeviceId(), m_activeRemoteInputSessionId, QStringLiteral("terminated by desktop user"));
    updateRemoteInputUi(RemoteInputStateInfo{});
}

} // namespace connect404
