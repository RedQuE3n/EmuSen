// Debug graphics buffers served to QML's Image by address (image://debug/<serial>/<kind>).
#include "debug_pictures.h"

#include <QtQml/QQmlEngine>

#include "emusen-qt-models/src/debug_pictures.cxxqt.h"

DebugPictures::DebugPictures(rust::Box<DebugImageSource> source)
    : QQuickImageProvider(QQuickImageProvider::Image)
    , m_source(std::move(source))
{
}

DebugPictures::~DebugPictures() = default;

QImage DebugPictures::requestImage(const QString &id, QSize *size, const QSize &requestedSize)
{
    QImage image = debugImageOf(*m_source, id);
    if (size)
        *size = image.size();
    if (requestedSize.isValid() && !image.isNull())
        image = image.scaled(requestedSize, Qt::KeepAspectRatio, Qt::FastTransformation);
    return image;
}

bool debugPicturesServe(const QObject &object, const QString &name, rust::Box<DebugImageSource> source)
{
    QQmlEngine *engine = qobject_cast<QQmlEngine *>(const_cast<QObject *>(&object));
    if (!engine)
        engine = qmlEngine(&object);
    if (!engine)
        return false;
    engine->removeImageProvider(name);
    engine->addImageProvider(name, new DebugPictures(std::move(source)));
    return true;
}
