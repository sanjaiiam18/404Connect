#pragma once

#include <QImage>
#include <QString>
#include <vector>

namespace connect404 {

/**
 * Pure-C++ ISO/IEC 18004 QR Code encoder (Byte mode, ECC Level M, versions 1..20).
 * Produces crisp high-contrast QImage matrices with quiet zone for reliable mobile scanning.
 */
class QrCode {
public:
    int size() const { return m_size; }
    bool moduleAt(int x, int y) const;

    static QrCode encodeText(const QString &text);
    QImage toImage(int targetPixels = 200, int quietZoneModules = 4) const;
    static QImage renderToImage(const QString &text, int targetPixels = 200, int quietZoneModules = 4);

private:
    int m_size = 0;
    std::vector<bool> m_modules;
};

}  // namespace connect404
