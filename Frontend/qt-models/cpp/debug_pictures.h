// Debug graphics buffers served to QML's Image by address (image://debug/<serial>/<kind>).
#ifndef EMUSEN_QT_MODELS_DEBUG_PICTURES_H
#define EMUSEN_QT_MODELS_DEBUG_PICTURES_H

#include <QtCore/QObject>
#include <QtCore/QString>
#include <QtGui/QImage>
#include <QtQuick/QQuickImageProvider>

#include "rust/cxx.h"

struct DebugImageSource;

class DebugPictures : public QQuickImageProvider
{
public:
    explicit DebugPictures(rust::Box<DebugImageSource> source);
    ~DebugPictures() override;
    QImage requestImage(const QString &id, QSize *size, const QSize &requestedSize) override;

private:
    rust::Box<DebugImageSource> m_source;
};

bool debugPicturesServe(const QObject &object, const QString &name, rust::Box<DebugImageSource> source);
void debugWatchPeer(const QObject &owner, const QObject &target, bool isSession);
#endif
