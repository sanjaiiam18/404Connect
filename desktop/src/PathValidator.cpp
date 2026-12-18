#include "PathValidator.h"

#include <QDir>
#include <QDirIterator>
#include <QFileInfo>
#include <QUrl>

namespace connect404 {

static bool hasTraversalSegment(const QString &rawPath) {
    const QString normalized = rawPath.trimmed().replace('\\', '/');
    const QStringList parts = normalized.split('/', Qt::SkipEmptyParts);
    return parts.contains(QStringLiteral(".."));
}

PathValidationResult PathValidator::collectValidatedFiles(const QStringList &rawInputs, int maxFiles) {
    PathValidationResult res;
    for (const QString &raw : rawInputs) {
        QString localPath = raw.trimmed();
        if (localPath.startsWith(QStringLiteral("file://"))) {
            QUrl u(localPath);
            if (!u.isLocalFile()) {
                res.rejectedReasons.append(QStringLiteral("Rejected non-local URL: %1").arg(raw));
                continue;
            }
            localPath = u.toLocalFile();
        }

        if (localPath.isEmpty() || hasTraversalSegment(localPath)) {
            res.rejectedReasons.append(QStringLiteral("Rejected unsafe path: %1").arg(raw));
            continue;
        }

        QFileInfo fi(localPath);
        if (!fi.exists()) {
            res.rejectedReasons.append(QStringLiteral("Missing path: %1").arg(localPath));
            continue;
        }
        if (fi.isSymLink()) {
            res.rejectedReasons.append(QStringLiteral("Rejected symlink: %1").arg(localPath));
            continue;
        }

        if (fi.isFile()) {
            if (!fi.isReadable()) {
                res.rejectedReasons.append(QStringLiteral("Unreadable file: %1").arg(localPath));
                continue;
            }
            const QString canon = fi.canonicalFilePath();
            if (!canon.isEmpty() && !res.validFiles.contains(canon)) {
                res.validFiles.append(canon);
            }
        } else if (fi.isDir()) {
            const QString rootCanon = QDir(fi.canonicalFilePath()).canonicalPath();
            if (rootCanon.isEmpty()) continue;
            QDirIterator it(rootCanon, QDir::Files | QDir::NoSymLinks | QDir::Readable, QDirIterator::Subdirectories);
            while (it.hasNext()) {
                if (res.validFiles.size() >= maxFiles) {
                    res.rejectedReasons.append(QStringLiteral("Folder expansion capped at %1 files").arg(maxFiles));
                    break;
                }
                const QString fpath = it.next();
                QFileInfo sub(fpath);
                const QString canon = sub.canonicalFilePath();
                if (!canon.isEmpty() && canon.startsWith(rootCanon + QLatin1Char('/'))) {
                    if (!res.validFiles.contains(canon)) {
                        res.validFiles.append(canon);
                    }
                }
            }
        } else {
            res.rejectedReasons.append(QStringLiteral("Unsupported special file: %1").arg(localPath));
        }

        if (res.validFiles.size() >= maxFiles) break;
    }
    return res;
}

} // namespace connect404
