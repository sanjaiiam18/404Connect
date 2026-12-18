#pragma once

#include <QString>
#include <QStringList>

namespace connect404 {

struct PathValidationResult {
    QStringList validFiles;
    QStringList rejectedReasons;
};

class PathValidator {
public:
    static PathValidationResult collectValidatedFiles(
        const QStringList &rawInputs,
        int maxFiles = 200);
};

} // namespace connect404
