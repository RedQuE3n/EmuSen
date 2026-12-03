// Debug graphics buffers served to QML's Image by address (image://debug/<serial>/<kind>).
#include "debug_pictures.h"

#include <QtCore/QMetaMethod>
#include <QtCore/QMetaObject>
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

namespace {
struct PeerWatcher final : QObject {
    QMetaObject::Connection destroyedConn;
    QMetaObject::Connection runConn;
    QMetaObject::Connection pauseConn;
    QMetaObject::Connection stepConn;
    explicit PeerWatcher(const QString &key, QObject *parent) : QObject(parent) { setObjectName(key); }
    void clear()
    {
        QObject::disconnect(destroyedConn);
        QObject::disconnect(runConn);
        QObject::disconnect(pauseConn);
        QObject::disconnect(stepConn);
        destroyedConn = {};
        runConn = {};
        pauseConn = {};
        stepConn = {};
    }
    ~PeerWatcher() override { clear(); }
};
} // namespace

void debugWatchPeer(const QObject &owner, const QObject &target, bool isSession)
{
    QObject *mutableOwner = const_cast<QObject *>(&owner);
    const QString key = isSession ? QStringLiteral("__dbg_peer_session") : QStringLiteral("__dbg_peer_telemetry");
    auto *watcher = static_cast<PeerWatcher *>(mutableOwner->findChild<QObject *>(key, Qt::FindDirectChildrenOnly));
    if (!watcher)
        watcher = new PeerWatcher(key, mutableOwner);
    watcher->clear();

    const QString ptrKey = QString::number(static_cast<quint64>(reinterpret_cast<quintptr>(&target)), 16);
    watcher->destroyedConn = QObject::connect(&target, &QObject::destroyed, mutableOwner, [mutableOwner, ptrKey, isSession]() {
        QMetaObject::invokeMethod(mutableOwner, isSession ? "clearSessionIf" : "clearTelemetryIf", Q_ARG(QString, ptrKey));
    });
    if (isSession) {
        const QMetaObject *tmo = target.metaObject();
        const QMetaObject *omo = mutableOwner->metaObject();
        int runIdx = tmo->indexOfSignal("runningChanged()");
        int pauseIdx = tmo->indexOfSignal("pausedChanged()");
        int stepIdx = tmo->indexOfSignal("debugStepped()");
        int refIdx = omo->indexOfMethod("refresh()");
        const auto queuedUnique = static_cast<Qt::ConnectionType>(Qt::QueuedConnection | Qt::UniqueConnection);
        if (runIdx >= 0 && refIdx >= 0)
            watcher->runConn = QObject::connect(&target, tmo->method(runIdx), mutableOwner, omo->method(refIdx), queuedUnique);
        if (pauseIdx >= 0 && refIdx >= 0)
            watcher->pauseConn = QObject::connect(&target, tmo->method(pauseIdx), mutableOwner, omo->method(refIdx), queuedUnique);
        if (stepIdx >= 0 && refIdx >= 0)
            watcher->stepConn = QObject::connect(&target, tmo->method(stepIdx), mutableOwner, omo->method(refIdx), queuedUnique);
    }
}
