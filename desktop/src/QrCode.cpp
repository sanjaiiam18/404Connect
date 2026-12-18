#include "QrCode.h"

#include <QColor>
#include <algorithm>
#include <array>
#include <cstdint>
#include <limits>
#include <vector>

namespace connect404 {

namespace {

// ISO/IEC 18004 ECC Level M parameters for Versions 1..20.
struct VersionEccM {
    int ecPerBlock;
    int g1Blocks;
    int g1Data;
    int g2Blocks;
    int g2Data;
};

constexpr std::array<VersionEccM, 20> kEccLevelM = {{
    {10,  1, 16,  0,  0},  // v1
    {16,  1, 28,  0,  0},  // v2
    {26,  1, 44,  0,  0},  // v3
    {18,  2, 32,  0,  0},  // v4
    {24,  2, 43,  0,  0},  // v5
    {16,  4, 27,  0,  0},  // v6
    {18,  4, 31,  0,  0},  // v7
    {22,  2, 38,  2, 39},  // v8
    {22,  3, 36,  2, 37},  // v9
    {26,  4, 43,  1, 44},  // v10
    {30,  1, 50,  4, 51},  // v11
    {22,  6, 36,  2, 37},  // v12
    {22,  8, 37,  1, 38},  // v13
    {24,  4, 40,  5, 41},  // v14
    {24,  5, 41,  5, 42},  // v15
    {28,  7, 45,  3, 46},  // v16
    {28, 10, 46,  1, 47},  // v17
    {26,  9, 43,  4, 44},  // v18
    {26,  3, 44, 11, 45},  // v19
    {26,  3, 41, 13, 42},  // v20
}};

int totalDataCodewords(int version) {
    const auto &p = kEccLevelM[version - 1];
    return p.g1Blocks * p.g1Data + p.g2Blocks * p.g2Data;
}

std::vector<int> alignmentPositions(int version) {
    if (version == 1) return {};
    const int numAlign = version / 7 + 2;
    const int step = (version == 32) ? 26 : ((version * 4 + numAlign * 2 + 1) / (numAlign * 2 - 2) * 2);
    std::vector<int> result;
    result.push_back(6);
    for (int pos = version * 4 + 10; static_cast<int>(result.size()) < numAlign; pos -= step) {
        result.insert(result.begin() + 1, pos);
    }
    return result;
}

uint8_t gfMul(uint8_t x, uint8_t y) {
    int z = 0;
    for (int i = 7; i >= 0; --i) {
        z = (z << 1) ^ ((z >> 7) * 0x11D);
        z ^= ((y >> i) & 1) * x;
    }
    return static_cast<uint8_t>(z);
}

std::vector<uint8_t> rsDivisor(int degree) {
    std::vector<uint8_t> result(degree, 0);
    result[degree - 1] = 1;
    uint8_t root = 1;
    for (int i = 0; i < degree; ++i) {
        for (int j = 0; j < degree; ++j) {
            result[j] = gfMul(result[j], root);
            if (j + 1 < degree) {
                result[j] ^= result[j + 1];
            }
        }
        root = gfMul(root, 0x02);
    }
    return result;
}

std::vector<uint8_t> rsRemainder(const std::vector<uint8_t> &data, const std::vector<uint8_t> &divisor) {
    std::vector<uint8_t> result(divisor.size(), 0);
    for (uint8_t b : data) {
        uint8_t factor = b ^ result[0];
        result.erase(result.begin());
        result.push_back(0);
        for (size_t i = 0; i < divisor.size(); ++i) {
            result[i] ^= gfMul(divisor[i], factor);
        }
    }
    return result;
}

void appendBits(std::vector<uint8_t> &buf, int &bitLen, uint32_t val, int len) {
    for (int i = len - 1; i >= 0; --i) {
        if ((bitLen & 7) == 0) {
            buf.push_back(0);
        }
        if ((val >> i) & 1) {
            buf[bitLen >> 3] |= static_cast<uint8_t>(1 << (7 - (bitLen & 7)));
        }
        ++bitLen;
    }
}

class MatrixBuilder {
public:
    explicit MatrixBuilder(int version)
        : m_version(version), m_size(version * 4 + 17),
          m_modules(m_size * m_size, false),
          m_isFunction(m_size * m_size, false) {
        drawFunctionPatterns();
    }

    int size() const { return m_size; }

    void setFunctionModule(int x, int y, bool isDark) {
        m_modules[y * m_size + x] = isDark;
        m_isFunction[y * m_size + x] = true;
    }

    bool get(int x, int y) const { return m_modules[y * m_size + x]; }

    void drawFinderPattern(int cx, int cy) {
        for (int dy = -4; dy <= 4; ++dy) {
            for (int dx = -4; dx <= 4; ++dx) {
                int x = cx + dx;
                int y = cy + dy;
                if (x >= 0 && x < m_size && y >= 0 && y < m_size) {
                    int dist = std::max(std::abs(dx), std::abs(dy));
                    setFunctionModule(x, y, dist != 2 && dist != 4);
                }
            }
        }
    }

    void drawAlignmentPattern(int cx, int cy) {
        for (int dy = -2; dy <= 2; ++dy) {
            for (int dx = -2; dx <= 2; ++dx) {
                setFunctionModule(cx + dx, cy + dy, std::max(std::abs(dx), std::abs(dy)) != 1);
            }
        }
    }

    void drawFormatBits(int mask) {
        // ECC Level M indicator = 0 (2 bits: 00).
        int data = (0 << 3) | mask;
        int rem = data;
        for (int i = 0; i < 10; ++i) {
            rem = (rem << 1) ^ ((rem >> 9) * 0x537);
        }
        int bits = ((data << 10) | rem) ^ 0x5412;

        for (int i = 0; i <= 5; ++i) setFunctionModule(8, i, ((bits >> i) & 1) != 0);
        setFunctionModule(8, 7, ((bits >> 6) & 1) != 0);
        setFunctionModule(8, 8, ((bits >> 7) & 1) != 0);
        setFunctionModule(7, 8, ((bits >> 8) & 1) != 0);
        for (int i = 9; i < 15; ++i) setFunctionModule(14 - i, 8, ((bits >> i) & 1) != 0);

        for (int i = 0; i < 8; ++i) setFunctionModule(m_size - 1 - i, 8, ((bits >> i) & 1) != 0);
        for (int i = 8; i < 15; ++i) setFunctionModule(8, m_size - 15 + i, ((bits >> i) & 1) != 0);
        setFunctionModule(8, m_size - 8, true);
    }

    void drawVersionBits() {
        if (m_version < 7) return;
        int rem = m_version;
        for (int i = 0; i < 12; ++i) {
            rem = (rem << 1) ^ ((rem >> 11) * 0x1F25);
        }
        int bits = (m_version << 12) | rem;
        for (int i = 0; i < 18; ++i) {
            bool bit = ((bits >> i) & 1) != 0;
            int a = m_size - 11 + i % 3;
            int b = i / 3;
            setFunctionModule(a, b, bit);
            setFunctionModule(b, a, bit);
        }
    }

    void drawFunctionPatterns() {
        for (int i = 0; i < m_size; ++i) {
            setFunctionModule(6, i, i % 2 == 0);
            setFunctionModule(i, 6, i % 2 == 0);
        }
        drawFinderPattern(3, 3);
        drawFinderPattern(m_size - 4, 3);
        drawFinderPattern(3, m_size - 4);

        const auto alignPos = alignmentPositions(m_version);
        const int numAlign = static_cast<int>(alignPos.size());
        for (int i = 0; i < numAlign; ++i) {
            for (int j = 0; j < numAlign; ++j) {
                if (!((i == 0 && j == 0) || (i == 0 && j == numAlign - 1) || (i == numAlign - 1 && j == 0))) {
                    drawAlignmentPattern(alignPos[i], alignPos[j]);
                }
            }
        }
        drawFormatBits(0);
        drawVersionBits();
    }

    void drawCodewords(const std::vector<uint8_t> &allCodewords) {
        size_t bitIdx = 0;
        const size_t totalBits = allCodewords.size() * 8;
        for (int right = m_size - 1; right >= 1; right -= 2) {
            if (right == 6) right = 5;
            for (int vert = 0; vert < m_size; ++vert) {
                for (int j = 0; j < 2; ++j) {
                    int x = right - j;
                    bool upward = ((right + 1) & 2) == 0;
                    int y = upward ? (m_size - 1 - vert) : vert;
                    if (!m_isFunction[y * m_size + x] && bitIdx < totalBits) {
                        bool dark = ((allCodewords[bitIdx >> 3] >> (7 - (bitIdx & 7))) & 1) != 0;
                        m_modules[y * m_size + x] = dark;
                        ++bitIdx;
                    }
                }
            }
        }
    }

    void applyMask(int mask) {
        for (int y = 0; y < m_size; ++y) {
            for (int x = 0; x < m_size; ++x) {
                if (m_isFunction[y * m_size + x]) continue;
                bool invert = false;
                switch (mask) {
                    case 0: invert = (x + y) % 2 == 0; break;
                    case 1: invert = y % 2 == 0; break;
                    case 2: invert = x % 3 == 0; break;
                    case 3: invert = (x + y) % 3 == 0; break;
                    case 4: invert = (x / 3 + y / 2) % 2 == 0; break;
                    case 5: invert = x * y % 2 + x * y % 3 == 0; break;
                    case 6: invert = (x * y % 2 + x * y % 3) % 2 == 0; break;
                    case 7: invert = ((x + y) % 2 + x * y % 3) % 2 == 0; break;
                }
                if (invert) {
                    m_modules[y * m_size + x] = !m_modules[y * m_size + x];
                }
            }
        }
    }

    static int finderPenaltyCountPatterns(const std::array<int, 7> &runHistory, int size) {
        int n = runHistory[1];
        bool core = n > 0 && runHistory[2] == n && runHistory[3] == n * 3 && runHistory[4] == n && runHistory[5] == n;
        int count = 0;
        if (core && runHistory[0] >= n * 4 && runHistory[6] >= n) ++count;
        if (core && runHistory[6] >= n * 4 && runHistory[0] >= n) ++count;
        (void)size;
        return count;
    }

    int getPenaltyScore() const {
        int result = 0;
        for (int y = 0; y < m_size; ++y) {
            bool runColor = false;
            int runX = 0;
            std::array<int, 7> hist = {};
            for (int x = 0; x < m_size; ++x) {
                bool color = get(x, y);
                if (color == runColor) {
                    ++runX;
                    if (runX == 5) result += 3;
                    else if (runX > 5) ++result;
                } else {
                    std::rotate(hist.rbegin(), hist.rbegin() + 1, hist.rend());
                    hist[0] = runX;
                    if (!runColor) result += finderPenaltyCountPatterns(hist, m_size) * 40;
                    runColor = color;
                    runX = 1;
                }
            }
            std::rotate(hist.rbegin(), hist.rbegin() + 1, hist.rend());
            hist[0] = runX;
            if (!runColor) result += finderPenaltyCountPatterns(hist, m_size) * 40;
        }
        for (int x = 0; x < m_size; ++x) {
            bool runColor = false;
            int runY = 0;
            std::array<int, 7> hist = {};
            for (int y = 0; y < m_size; ++y) {
                bool color = get(x, y);
                if (color == runColor) {
                    ++runY;
                    if (runY == 5) result += 3;
                    else if (runY > 5) ++result;
                } else {
                    std::rotate(hist.rbegin(), hist.rbegin() + 1, hist.rend());
                    hist[0] = runY;
                    if (!runColor) result += finderPenaltyCountPatterns(hist, m_size) * 40;
                    runColor = color;
                    runY = 1;
                }
            }
            std::rotate(hist.rbegin(), hist.rbegin() + 1, hist.rend());
            hist[0] = runY;
            if (!runColor) result += finderPenaltyCountPatterns(hist, m_size) * 40;
        }
        for (int y = 0; y < m_size - 1; ++y) {
            for (int x = 0; x < m_size - 1; ++x) {
                bool c = get(x, y);
                if (c == get(x + 1, y) && c == get(x, y + 1) && c == get(x + 1, y + 1)) {
                    result += 3;
                }
            }
        }
        int dark = 0;
        for (bool b : m_modules) if (b) ++dark;
        int total = m_size * m_size;
        int k = (std::abs(dark * 20 - total * 10) + total - 1) / total - 1;
        if (k > 0) result += k * 10;
        return result;
    }

    std::vector<bool> takeModules() { return std::move(m_modules); }

private:
    int m_version;
    int m_size;
    std::vector<bool> m_modules;
    std::vector<bool> m_isFunction;
};

}  // namespace

bool QrCode::moduleAt(int x, int y) const {
    if (x < 0 || y < 0 || x >= m_size || y >= m_size) return false;
    return m_modules[static_cast<size_t>(y * m_size + x)];
}

QrCode QrCode::encodeText(const QString &text) {
    const QByteArray utf8 = text.toUtf8();
    const int dataBytes = utf8.size();

    int chosenVersion = -1;
    for (int v = 1; v <= 20; ++v) {
        const int ccBits = (v <= 9) ? 8 : 16;
        const int neededBits = 4 + ccBits + dataBytes * 8;
        if (neededBits <= totalDataCodewords(v) * 8) {
            chosenVersion = v;
            break;
        }
    }
    if (chosenVersion < 0) {
        return QrCode{};
    }

    const int capacityBits = totalDataCodewords(chosenVersion) * 8;
    const int ccBits = (chosenVersion <= 9) ? 8 : 16;
    std::vector<uint8_t> dataCodewords;
    int bitLen = 0;
    appendBits(dataCodewords, bitLen, 0x4, 4);  // Byte mode
    appendBits(dataCodewords, bitLen, static_cast<uint32_t>(dataBytes), ccBits);
    for (int i = 0; i < dataBytes; ++i) {
        appendBits(dataCodewords, bitLen, static_cast<uint8_t>(utf8[i]), 8);
    }
    const int terminatorBits = std::min(4, capacityBits - bitLen);
    appendBits(dataCodewords, bitLen, 0, terminatorBits);
    while ((bitLen & 7) != 0) {
        appendBits(dataCodewords, bitLen, 0, 1);
    }
    for (uint8_t padByte = 0xEC; bitLen < capacityBits; padByte ^= 0xEC ^ 0x11) {
        appendBits(dataCodewords, bitLen, padByte, 8);
    }

    const auto &ecc = kEccLevelM[chosenVersion - 1];
    const auto divisor = rsDivisor(ecc.ecPerBlock);
    const int totalBlocks = ecc.g1Blocks + ecc.g2Blocks;
    std::vector<std::vector<uint8_t>> blocks;
    blocks.reserve(totalBlocks);

    size_t offset = 0;
    for (int i = 0; i < totalBlocks; ++i) {
        const int len = (i < ecc.g1Blocks) ? ecc.g1Data : ecc.g2Data;
        std::vector<uint8_t> dat(dataCodewords.begin() + offset, dataCodewords.begin() + offset + len);
        offset += len;
        std::vector<uint8_t> ec = rsRemainder(dat, divisor);
        if (i < ecc.g1Blocks && ecc.g2Data > ecc.g1Data) {
            dat.push_back(0);  // Placeholder for interleaving short blocks
        }
        dat.insert(dat.end(), ec.begin(), ec.end());
        blocks.push_back(std::move(dat));
    }

    const int maxBlockLen = ecc.g1Data + (ecc.g2Blocks > 0 ? 1 : 0) + ecc.ecPerBlock;
    std::vector<uint8_t> allCodewords;
    allCodewords.reserve(totalDataCodewords(chosenVersion) + totalBlocks * ecc.ecPerBlock);
    for (int col = 0; col < maxBlockLen; ++col) {
        for (int b = 0; b < totalBlocks; ++b) {
            if (col == ecc.g1Data && b < ecc.g1Blocks && ecc.g2Blocks > 0) {
                continue;  // Skip placeholder
            }
            allCodewords.push_back(blocks[b][col]);
        }
    }

    MatrixBuilder builder(chosenVersion);
    builder.drawCodewords(allCodewords);

    int bestMask = 0;
    int bestPenalty = std::numeric_limits<int>::max();
    for (int mask = 0; mask < 8; ++mask) {
        builder.applyMask(mask);
        builder.drawFormatBits(mask);
        int penalty = builder.getPenaltyScore();
        if (penalty < bestPenalty) {
            bestPenalty = penalty;
            bestMask = mask;
        }
        builder.applyMask(mask);  // Revert XOR mask
    }
    builder.applyMask(bestMask);
    builder.drawFormatBits(bestMask);

    QrCode out;
    out.m_size = builder.size();
    out.m_modules = builder.takeModules();
    return out;
}

QImage QrCode::toImage(int targetPixels, int quietZoneModules) const {
    if (m_size <= 0) return QImage();
    const int totalModules = m_size + quietZoneModules * 2;
    const int scale = std::max(1, targetPixels / totalModules);
    const int imgSize = totalModules * scale;

    QImage img(imgSize, imgSize, QImage::Format_RGB32);
    img.fill(Qt::white);

    for (int y = 0; y < m_size; ++y) {
        for (int x = 0; x < m_size; ++x) {
            if (moduleAt(x, y)) {
                const int px = (x + quietZoneModules) * scale;
                const int py = (y + quietZoneModules) * scale;
                for (int dy = 0; dy < scale; ++dy) {
                    QRgb *row = reinterpret_cast<QRgb *>(img.scanLine(py + dy));
                    for (int dx = 0; dx < scale; ++dx) {
                        row[px + dx] = qRgb(7, 11, 18);  // Deep crisp #070B12 black
                    }
                }
            }
        }
    }
    return img;
}

QImage QrCode::renderToImage(const QString &text, int targetPixels, int quietZoneModules) {
    return encodeText(text).toImage(targetPixels, quietZoneModules);
}

}  // namespace connect404
