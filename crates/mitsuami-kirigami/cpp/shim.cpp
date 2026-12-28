#include "shim.h"

#include <dlfcn.h>
#include <qpa/qplatformnativeinterface.h>

#include <QAbstractEventDispatcher>
#include <QAbstractTableModel>
#include <QAccessible>
#include <QApplication>
#include <QClipboard>
#include <QCursor>
#include <QDBusArgument>
#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusError>
#include <QDBusMessage>
#include <QDBusMetaType>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDesktopServices>
#include <QDragEnterEvent>
#include <QDragLeaveEvent>
#include <QDropEvent>
#include <QFile>
#include <QFileInfo>
#include <QFont>
#include <QFontDatabase>
#include <QFontInfo>
#include <QHash>
#include <QIcon>
#include <QImage>
#include <QInputMethod>
#include <QInputMethodEvent>
#include <QKeyEvent>
#include <QLibraryInfo>
#include <QLocale>
#include <QMessageBox>
#include <QMimeData>
#include <QMimeDatabase>
#include <QMouseEvent>
#include <QMutex>
#include <QPainter>
#include <QPainterPath>
#include <QPalette>
#include <QPixmap>
#include <QPixmapCache>
#include <QPointer>
#include <QQmlComponent>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQmlProperty>
#include <QQuickImageProvider>
#include <QQuickItem>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QScreen>
#include <QSessionManager>
#include <QSettings>
#include <QThread>
#include <QThreadPool>
#include <QTimeZone>
#include <QTimer>
#include <QTranslator>
#include <QUrl>
#include <QWheelEvent>
#include <atomic>
#include <cmath>
#include <cstring>
#include <functional>
#include <memory>
#include <optional>
#include <utility>
#include <vector>

static mq_callback g_callback = nullptr;
static mq_input_callback g_input = nullptr;
static mq_gone_callback g_gone = nullptr;
static QQmlEngine* g_engine = nullptr;
// The window the user last used, which a click on a notification raises.
static QPointer<QWindow> g_last_focus;

// Pixels the app has in memory, for QML `Image`s: `image://mitsuami/<key>`.
// Qt may ask from its image loading thread, hence the lock; QImages are
// implicitly shared, so handing one out copies nothing.
class PixelsProvider : public QQuickImageProvider {
 public:
  PixelsProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}

  QImage requestImage(const QString& id, QSize* size,
                      const QSize& requested) override {
    QImage image;
    {
      QMutexLocker lock(&mutex);
      image = images.value(id.toULongLong());
    }
    if (size) *size = image.size();
    if (requested.isValid() && !image.isNull() && requested != image.size())
      image = image.scaled(requested, Qt::IgnoreAspectRatio,
                           Qt::SmoothTransformation);
    return image;
  }

  void set(quint64 key, QImage image) {
    QMutexLocker lock(&mutex);
    images.insert(key, image);
  }

  void remove(quint64 key) {
    QMutexLocker lock(&mutex);
    images.remove(key);
  }

 private:
  QMutex mutex;
  QHash<quint64, QImage> images;
};

// Owned by the engine.
static PixelsProvider* g_pixels = nullptr;
static QThread* g_main_thread = nullptr;
static QHash<QString, QQmlComponent*> g_components;

// Set when the main thread's thread-locals are being destroyed, as the
// process exits: Qt's thread data goes then too, and nothing may touch Qt.
// Created after Qt's, so destroyed before it. Qt would deliver the events
// still queued (a `deleteLater`) while its thread data goes, when objects
// can't be deleted safely any more: they're dropped instead.
static std::atomic<bool> g_exiting = false;
struct ExitSentinel {
  ~ExitSentinel() {
    g_exiting = true;
    QCoreApplication::removePostedEvents(nullptr, 0);
  }
};
static thread_local ExitSentinel g_exit_sentinel;

static void call(uint64_t key, int32_t kind, double x = 0, double y = 0) {
  if (g_callback && !g_exiting) g_callback(key, kind, x, y);
}

static char* dup(const QString& s) {
  QByteArray bytes = s.toUtf8();
  char* out = static_cast<char*>(malloc(bytes.size() + 1));
  memcpy(out, bytes.constData(), bytes.size() + 1);
  return out;
}

void Receiver::fire() {
  // Disconnected before the call, which may delete the sender (and so
  // this); the key is copied for the same reason.
  uint64_t k = key;
  if (once) {
    QObject::disconnect(sender(), nullptr, this, nullptr);
    deleteLater();
  }
  call(k, MQ_SIGNAL);
}
Receiver::~Receiver() { call(key, MQ_DROPPED); }

// ------------------------------------------------------------ drawn items

DrawnItem::DrawnItem(uint64_t key) : key(key) {
  setAntialiasing(true);
  setAcceptedMouseButtons(Qt::LeftButton);
}

DrawnItem::~DrawnItem() { call(key, MQ_DROPPED); }

void DrawnItem::setOps(const float* data, int32_t count) {
  ops = QVector<float>(data, data + count);
  update();
}

// The display list, flattened by Rust (see `custom.rs`): per op, its kind
// (0 fill, 1 stroke), line width, RGBA in 0…1 and a shape: 0 rect, 1 rounded
// rect, 2 ellipse, 3 path (element count, then per element 0 move, 1 line,
// 2 curve, 3 close with their points).
void DrawnItem::paint(QPainter* painter) {
  painter->setRenderHint(QPainter::Antialiasing);
  int i = 0, n = ops.size();
  auto next = [&]() { return i < n ? ops[i++] : 0.0f; };
  while (i < n) {
    int kind = int(next());
    float width = next();
    float r = next(), g = next(), b = next(), a = next();
    QColor color = QColor::fromRgbF(r, g, b, a);
    QPainterPath path;
    switch (int(next())) {
      case 0: {
        float x = next(), y = next(), w = next(), h = next();
        path.addRect(x, y, w, h);
        break;
      }
      case 1: {
        float x = next(), y = next(), w = next(), h = next(), radius = next();
        radius = qMin(radius, qMin(w, h) / 2);
        path.addRoundedRect(x, y, w, h, radius, radius);
        break;
      }
      case 2: {
        float x = next(), y = next(), w = next(), h = next();
        path.addEllipse(x, y, w, h);
        break;
      }
      default: {
        int elements = int(next());
        for (int e = 0; e < elements; e++) {
          switch (int(next())) {
            case 0: {
              float x = next(), y = next();
              path.moveTo(x, y);
              break;
            }
            case 1: {
              float x = next(), y = next();
              path.lineTo(x, y);
              break;
            }
            case 2: {
              float x1 = next(), y1 = next(), x2 = next(), y2 = next(),
                    x = next(), y = next();
              path.cubicTo(x1, y1, x2, y2, x, y);
              break;
            }
            default:
              path.closeSubpath();
          }
        }
      }
    }
    if (kind == 0) {
      painter->fillPath(path, color);
    } else {
      QPen pen(color);
      pen.setWidthF(width);
      painter->strokePath(path, pen);
    }
  }
}

void DrawnItem::mousePressEvent(QMouseEvent* event) {
  call(key, MQ_POINTER_DOWN, event->position().x(), event->position().y());
  event->accept();
}

void DrawnItem::mouseReleaseEvent(QMouseEvent* event) {
  call(key, MQ_POINTER_UP, event->position().x(), event->position().y());
  event->accept();
}

// ------------------------------------------------------ GPU surface input

// Takes a GPU surface's input, filling its item (a focus scope, so focus
// given to the item comes here), and reports it. Its key events carry the
// native scan code, which is the XKB key code (evdev + 8) on X11 and
// Wayland, and the keysym as its native virtual key. Without `takes` it takes
// nothing, so the pointer goes on to what's under it. Taking text, it reports
// what keys type, and takes input methods' commits (`ItemAcceptsInputMethod`),
// which open by its caret.
class SurfaceInputItem : public QQuickItem {
 public:
  SurfaceInputItem(QQuickItem* parent, uint64_t key)
      : QQuickItem(parent), key(key) {
    setParent(parent);
    setFocus(true);
    auto fill = [this]() { setSize(parentItem()->size()); };
    connect(parent, &QQuickItem::widthChanged, this, fill);
    connect(parent, &QQuickItem::heightChanged, this, fill);
    fill();
  }
  ~SurfaceInputItem() override { call(key, MQ_DROPPED); }

  void configure(bool takes_, bool grabbed_, bool locked_) {
    takes = takes_;
    grabbed = grabbed_;
    locked = locked_;
    setAcceptedMouseButtons(takes ? Qt::AllButtons : Qt::NoButton);
    setAcceptHoverEvents(takes);
    setActiveFocusOnTab(takes);
    showCursor();
    updateInputMethod();
  }

  void setTextInput(bool on) {
    textInput = on;
    updateInputMethod();
  }

  // Off, keys still type, but no input method composes: the item
  // doesn't accept one, and tells it it's not enabled.
  void setInputMethod(bool on) {
    inputMethod = on;
    updateInputMethod();
  }

  void setCaret(std::optional<QRectF> at) {
    caret = at;
    if (hasActiveFocus())
      QGuiApplication::inputMethod()->update(Qt::ImCursorRectangle);
  }

  // The app's cursor: none (the platform's), or one of its own. A lock
  // hides it whatever it is.
  void setChosenCursor(std::optional<QCursor> cursor) {
    chosen = std::move(cursor);
    showCursor();
  }

  bool takes = false, grabbed = false, locked = false, textInput = false,
       inputMethod = true;
  std::optional<QCursor> chosen;
  std::optional<QRectF> caret;

 protected:
  bool event(QEvent* event) override {
    // Taken before the window's shortcuts, while grabbed: Qt then
    // delivers it as a key press.
    if (event->type() == QEvent::ShortcutOverride && takes && grabbed) {
      event->accept();
      return true;
    }
    return QQuickItem::event(event);
  }

  void keyPressEvent(QKeyEvent* event) override { onKey(event, MQ_KEY_DOWN); }
  void keyReleaseEvent(QKeyEvent* event) override { onKey(event, MQ_KEY_UP); }

  // What input methods ask of a text field. A terminal-like surface
  // wants no predictions or capitals of the input method's own.
  QVariant inputMethodQuery(Qt::InputMethodQuery query) const override {
    switch (query) {
      case Qt::ImEnabled:
        return composes();
      case Qt::ImCursorRectangle:
        return caret.value_or(QRectF());
      case Qt::ImHints:
        return int(Qt::ImhNoPredictiveText | Qt::ImhNoAutoUppercase);
      case Qt::ImSurroundingText:
        return QString();
      case Qt::ImCursorPosition:
      case Qt::ImAnchorPosition:
        return 0;
      default:
        return QQuickItem::inputMethodQuery(query);
    }
  }

  // A commit is text; the composition in progress is its preedit, with
  // its caret where the `Cursor` attribute is shown (a length of 0 hides
  // it). A commit ends the composition first, then a new one may start.
  void inputMethodEvent(QInputMethodEvent* event) override {
    if (!composes()) return event->ignore();
    QString preedit = event->preeditString();
    int cursor = -1;
    for (const QInputMethodEvent::Attribute& attribute : event->attributes()) {
      if (attribute.type == QInputMethodEvent::Cursor && attribute.length != 0)
        cursor =
            int(preedit.left(qBound(0, attribute.start, int(preedit.size())))
                    .toUtf8()
                    .size());
    }
    if (!event->commitString().isEmpty()) {
      reportPreedit(QString(), -1);
      if (g_input && !g_exiting) {
        QByteArray text = event->commitString().toUtf8();
        g_input(key, MQ_TEXT, 0, 0, 0, 0, text.constData(), 0);
      }
    }
    reportPreedit(preedit, preedit.isEmpty() ? -1 : cursor);
    event->accept();
  }

  // The composition, if it changed since it was last reported.
  void reportPreedit(const QString& text, int cursor) {
    if (text == shownPreedit && cursor == shownCursor) return;
    shownPreedit = text;
    shownCursor = cursor;
    if (!g_input || g_exiting) return;
    QByteArray utf8 = text.toUtf8();
    g_input(key, MQ_PREEDIT, cursor, 0, 0, 0, utf8.constData(), 0);
  }
  QString shownPreedit;
  int shownCursor = -1;

  void mousePressEvent(QMouseEvent* event) override {
    if (!takes) return event->ignore();
    forceActiveFocus(Qt::MouseFocusReason);
    report(MQ_BUTTON_DOWN, button(event->button()), event->modifiers(),
           event->position());
    event->accept();
  }
  void mouseReleaseEvent(QMouseEvent* event) override {
    report(MQ_BUTTON_UP, button(event->button()), event->modifiers(),
           event->position());
    event->accept();
  }
  // While a button is held, the pointer's moves come here wherever it is.
  void mouseMoveEvent(QMouseEvent* event) override {
    if (!locked) report(MQ_MOVE, 0, event->modifiers(), event->position());
    event->accept();
  }
  void hoverMoveEvent(QHoverEvent* event) override {
    if (!locked) report(MQ_MOVE, 0, event->modifiers(), event->position());
  }
  void hoverLeaveEvent(QHoverEvent* event) override {
    report(MQ_LEAVE, 0, event->modifiers(), QPointF());
  }
  // Qt's deltas are positive up and left; ours towards the end.
  void wheelEvent(QWheelEvent* event) override {
    if (!takes) return event->ignore();
    QPoint pixels = event->pixelDelta();
    if (!pixels.isNull())
      report(MQ_SCROLL_POINTS, 0, event->modifiers(),
             QPointF(-pixels.x(), -pixels.y()));
    else
      report(MQ_SCROLL_LINES, 0, event->modifiers(),
             QPointF(-event->angleDelta().x() / 120.0,
                     -event->angleDelta().y() / 120.0));
    event->accept();
  }

 private:
  bool takesText() const { return takes && textInput; }
  bool composes() const { return takesText() && inputMethod; }

  void updateInputMethod() {
    setFlag(QQuickItem::ItemAcceptsInputMethod, composes());
    if (hasActiveFocus())
      QGuiApplication::inputMethod()->update(Qt::ImEnabled | Qt::ImHints |
                                             Qt::ImCursorRectangle);
  }

  // The character a key types unmodified: Qt's key, which names a
  // letter by its capital. Qt's own keys (arrows, dead keys) are past
  // Unicode's planes.
  static uint32_t unmodified(int key) {
    if (key < 0x20 || key >= 0x110000 || key == 0x7f ||
        (key >= 0xd800 && key < 0xe000))
      return 0;
    return uint32_t(QChar::toLower(char32_t(key)));
  }

  void showCursor() {
    if (locked)
      setCursor(Qt::BlankCursor);
    else if (chosen)
      setCursor(*chosen);
    else
      unsetCursor();
  }

  void onKey(QKeyEvent* event, int32_t kind) {
    if (!takes) return event->ignore();
    // Control+Tab leaves the surface, as it leaves a text view (the
    // window's Tab order moves on); a grab takes it too.
    bool tab = event->key() == Qt::Key_Tab || event->key() == Qt::Key_Backtab;
    if (tab && (event->modifiers() & Qt::ControlModifier) && !grabbed)
      return event->ignore();
    event->accept();
    // Qt repeats a held key as releases and presses; the platform's
    // repeat is the presses.
    if (event->isAutoRepeat() && kind == MQ_KEY_UP) return;
    int32_t flags =
        modifiers(event->modifiers()) | (event->isAutoRepeat() ? MQ_REPEAT : 0);
    // What a press typed: with Control or Meta, Qt's text is a control
    // character or a shortcut's, not typing.
    QString typed;
    if (kind == MQ_KEY_DOWN && takesText() &&
        !(event->modifiers() & (Qt::ControlModifier | Qt::MetaModifier)))
      for (QChar c : event->text())
        if (c.category() != QChar::Other_Control) typed += c;
    QByteArray text = typed.toUtf8();
    if (g_input && !g_exiting)
      g_input(key, kind, int32_t(event->nativeScanCode()), flags,
              event->nativeVirtualKey(), 0,
              typed.isEmpty() ? nullptr : text.constData(),
              unmodified(event->key()));
  }

  void report(int32_t kind, int32_t code, Qt::KeyboardModifiers mods,
              QPointF at) {
    if (g_input && !g_exiting)
      g_input(key, kind, code, modifiers(mods), at.x(), at.y(), nullptr, 0);
  }

  static int32_t modifiers(Qt::KeyboardModifiers mods) {
    return (mods & Qt::ShiftModifier ? MQ_SHIFT : 0) |
           (mods & Qt::ControlModifier ? MQ_CONTROL : 0) |
           (mods & Qt::AltModifier ? MQ_ALT : 0) |
           (mods & Qt::MetaModifier ? MQ_META : 0);
  }

  static int32_t button(Qt::MouseButton button) {
    switch (button) {
      case Qt::LeftButton:
        return 0;
      case Qt::RightButton:
        return 1;
      case Qt::MiddleButton:
        return 2;
      case Qt::BackButton:
        return 3;
      case Qt::ForwardButton:
        return 4;
      default:
        for (int i = 0; i < 32; i++)
          if (uint(button) == (1u << i)) return 5 + i;
        return 5;
    }
  }

  uint64_t key;
};

// --------------------------------------------------------- window filters

// Refuses the user's requests to close a window, and passes them on: the
// app decides.
class CloseFilter : public QObject {
 public:
  CloseFilter(QObject* parent, uint64_t key) : QObject(parent), key(key) {}
  ~CloseFilter() override { call(key, MQ_DROPPED); }

 protected:
  bool eventFilter(QObject*, QEvent* event) override {
    if (event->type() != QEvent::Close) return false;
    event->ignore();
    call(key, MQ_CLOSE);
    return true;
  }

 private:
  uint64_t key;
};

static Qt::KeyboardModifiers qt_modifiers(int32_t flags) {
  Qt::KeyboardModifiers mods;
  if (flags & MQ_SHIFT) mods |= Qt::ShiftModifier;
  if (flags & MQ_CONTROL) mods |= Qt::ControlModifier;
  if (flags & MQ_ALT) mods |= Qt::AltModifier;
  if (flags & MQ_META) mods |= Qt::MetaModifier;
  return mods;
}

// A node's keys. Qt Quick sends a key press to the focused item, then up
// its parent items until one accepts it, so this filter on the node's item
// sees only what the items inside didn't use.
class KeyFilter : public QObject {
 public:
  KeyFilter(QObject* parent, uint64_t key) : QObject(parent), key(key) {}
  ~KeyFilter() override { call(key, MQ_DROPPED); }
  QList<QPair<int, Qt::KeyboardModifiers>> keys;

 protected:
  // The shortcuts' offer of a key comes up from the focused item as its
  // press does: taking it keeps the window's own (a dialog's Escape)
  // from running, and the press then comes.
  bool eventFilter(QObject*, QEvent* event) override {
    if (event->type() != QEvent::KeyPress &&
        event->type() != QEvent::ShortcutOverride)
      return false;
    auto* press = static_cast<QKeyEvent*>(event);
    // Shift+Tab comes as Backtab, and the keypad's Enter is Return.
    int k = press->key();
    if (k == Qt::Key_Backtab) k = Qt::Key_Tab;
    if (k == Qt::Key_Enter) k = Qt::Key_Return;
    Qt::KeyboardModifiers mods =
        press->modifiers() & (Qt::ShiftModifier | Qt::ControlModifier |
                              Qt::AltModifier | Qt::MetaModifier);
    // A search field's suggestions take their keys first, while they
    // show (`mitsuamiKeysPaused`).
    if (mods == Qt::NoModifier &&
        parent()->property("mitsuamiKeysPaused").toBool() &&
        (k == Qt::Key_Up || k == Qt::Key_Down || k == Qt::Key_Escape ||
         k == Qt::Key_Return))
      return false;
    for (int i = 0; i < keys.size(); i++) {
      if (keys[i].first == k && keys[i].second == mods) {
        press->accept();
        if (event->type() == QEvent::KeyPress) call(key, MQ_KEY, i);
        return true;
      }
    }
    return false;
  }

 private:
  uint64_t key;
};

// Tab and Shift+Tab follow a window-wide order, wrapping around. Qt Quick's
// own chain follows item order within each parent.
class TabOrder : public QObject {
 public:
  TabOrder(QQuickWindow* window) : QObject(window), window(window) {}
  QList<QPointer<QQuickItem>> order;

 protected:
  bool eventFilter(QObject*, QEvent* event) override {
    if (event->type() != QEvent::KeyPress) return false;
    auto* key = static_cast<QKeyEvent*>(event);
    bool shift = key->modifiers() & Qt::ShiftModifier;
    bool forward = key->key() == Qt::Key_Tab && !shift;
    bool backward =
        key->key() == Qt::Key_Backtab || (key->key() == Qt::Key_Tab && shift);
    if (!forward && !backward) return false;
    // Popups (dialogs, menus) keep Qt's own chain.
    if (!window->activeFocusItem() || isInPopup(window->activeFocusItem()))
      return false;
    // A GPU surface that takes input takes Tab too; Control+Tab leaves
    // it, unless it's grabbed.
    if (auto* surface =
            dynamic_cast<SurfaceInputItem*>(window->activeFocusItem());
        surface && surface->takes &&
        (surface->grabbed || !(key->modifiers() & Qt::ControlModifier)))
      return false;
    // So does a text area that can be edited, as Qt's does (it types
    // a tab); Control+Tab and Shift+Tab leave it.
    if (QQuickItem* focus = window->activeFocusItem();
        forward && focus && focus->inherits("QQuickTextEdit") &&
        !focus->property("readOnly").toBool() &&
        !(key->modifiers() & Qt::ControlModifier))
      return false;
    int n = order.size(), at = -1;
    for (QQuickItem* f = window->activeFocusItem(); f && at < 0;
         f = f->parentItem())
      for (int i = 0; i < n; i++)
        if (order[i] == f) {
          at = i;
          break;
        }
    for (int s = 1; s <= n; s++) {
      int i = at < 0 ? (forward ? s - 1 : n - s)
                     : (forward ? (at + s) % n : (at + n - s) % n);
      QQuickItem* item = order[i];
      if (item && item->isEnabled() && item->isVisible()) {
        item->forceActiveFocus(forward ? Qt::TabFocusReason
                                       : Qt::BacktabFocusReason);
        return true;
      }
    }
    return true;
  }

 private:
  bool isInPopup(QQuickItem* item) {
    QQuickItem* overlay = window->property("overlay").value<QQuickItem*>();
    for (; item; item = item->parentItem())
      if (item == overlay) return true;
    return false;
  }
  QQuickWindow* window;
};

// ------------------------------------------------------------- row models

// A list's or table's rows: their keys, with a column per table column (a
// list's one), each cell showing its row's key as `mitsuamiKey` (and
// `display`, which a table's header looks for). Rust changes it a run of
// rows at a time, as a Qt model does, so the view keeps the delegates of
// the rows that stay.
class RowModel : public QAbstractTableModel {
 public:
  RowModel(QObject* parent, int columns)
      : QAbstractTableModel(parent), columns(columns) {}
  int rowCount(const QModelIndex& parent = QModelIndex()) const override {
    return parent.isValid() ? 0 : keys.size();
  }
  int columnCount(const QModelIndex& parent = QModelIndex()) const override {
    return parent.isValid() ? 0 : columns;
  }
  QVariant data(const QModelIndex& index, int role) const override {
    if ((role != Qt::DisplayRole && role != KeyRole) ||
        !checkIndex(index, CheckIndexOption::IndexIsValid))
      return QVariant();
    return keys.at(index.row());
  }
  QHash<int, QByteArray> roleNames() const override {
    return {{Qt::DisplayRole, "display"}, {KeyRole, "mitsuamiKey"}};
  }

  static QStringList strings(const uint64_t* keys, int32_t count) {
    QStringList list;
    list.reserve(count);
    for (int i = 0; i < count; i++) list << QString::number(keys[i]);
    return list;
  }
  void insert(int at, const uint64_t* added, int32_t count) {
    beginInsertRows(QModelIndex(), at, at + count - 1);
    QStringList list = strings(added, count);
    for (int i = 0; i < count; i++) keys.insert(at + i, list.at(i));
    endInsertRows();
  }
  void remove(int at, int count) {
    beginRemoveRows(QModelIndex(), at, at + count - 1);
    keys.remove(at, count);
    endRemoveRows();
  }
  // `to`: where the first row is after the move. Qt's destination is
  // the row they go before, before the move.
  void move(int from, int count, int to) {
    int before = to > from ? to + count : to;
    if (!beginMoveRows(QModelIndex(), from, from + count - 1, QModelIndex(),
                       before))
      return;
    QStringList moved = keys.mid(from, count);
    keys.remove(from, count);
    for (int i = 0; i < count; i++) keys.insert(to + i, moved.at(i));
    endMoveRows();
  }
  void reset(const uint64_t* all, int32_t count) {
    beginResetModel();
    keys = strings(all, count);
    endResetModel();
  }
  void setColumns(int count) {
    if (count > columns) {
      beginInsertColumns(QModelIndex(), columns, count - 1);
      columns = count;
      endInsertColumns();
    } else if (count < columns) {
      beginRemoveColumns(QModelIndex(), count, columns - 1);
      columns = count;
      endRemoveColumns();
    }
  }

 private:
  static constexpr int KeyRole = Qt::UserRole;
  QStringList keys;
  int columns;
};

// A tree's rows: each a key, under its parent (the top under key 0), with
// the children Rust sent, which are those of open rows. `hasChildren` is
// whether a row opens, children or not, so the view shows its indicator
// and opens it while its children are still to come. Rust changes it a run
// of a parent's rows at a time, as a Qt model does, so the view keeps its
// delegates and its rows' open state; removing a row removes its subtree.
class TreeModel : public QAbstractItemModel {
 public:
  explicit TreeModel(QObject* parent) : QAbstractItemModel(parent) {
    nodes.insert(0, &root);
  }
  ~TreeModel() override {
    for (Node* child : root.children) destroy(child);
  }
  QModelIndex index(int row, int column,
                    const QModelIndex& parent = QModelIndex()) const override {
    const Node* p = nodeOf(parent);
    if (column != 0 || row < 0 || row >= p->children.size())
      return QModelIndex();
    return createIndex(row, 0, p->children.at(row));
  }
  QModelIndex parent(const QModelIndex& child) const override {
    if (!child.isValid()) return QModelIndex();
    return indexOf(nodeOf(child)->parent);
  }
  int rowCount(const QModelIndex& parent = QModelIndex()) const override {
    return parent.column() > 0 ? 0 : nodeOf(parent)->children.size();
  }
  int columnCount(const QModelIndex& = QModelIndex()) const override {
    return 1;
  }
  bool hasChildren(const QModelIndex& parent = QModelIndex()) const override {
    return parent.isValid() ? nodeOf(parent)->expandable
                            : !root.children.isEmpty();
  }
  QVariant data(const QModelIndex& index, int role) const override {
    if ((role != Qt::DisplayRole && role != KeyRole) ||
        !checkIndex(index, CheckIndexOption::IndexIsValid))
      return QVariant();
    return nodeOf(index)->text;
  }
  QHash<int, QByteArray> roleNames() const override {
    return {{Qt::DisplayRole, "display"}, {KeyRole, "mitsuamiKey"}};
  }

  void insert(uint64_t parentKey, int at, const uint64_t* keys,
              const uint8_t* expandable, int32_t count) {
    Node* p = nodes.value(parentKey);
    if (!p || count <= 0) return;
    beginInsertRows(indexOf(p), at, at + count - 1);
    for (int i = 0; i < count; i++) {
      Node* node = new Node{keys[i], QString::number(keys[i]), p,
                            {},      expandable[i] != 0,       0};
      nodes.insert(keys[i], node);
      p->children.insert(at + i, node);
    }
    renumber(p, at);
    endInsertRows();
  }
  void remove(uint64_t parentKey, int at, int count) {
    Node* p = nodes.value(parentKey);
    if (!p || count <= 0) return;
    beginRemoveRows(indexOf(p), at, at + count - 1);
    for (int i = 0; i < count; i++) destroy(p->children.at(at + i));
    p->children.remove(at, count);
    renumber(p, at);
    endRemoveRows();
  }
  // `to`: where the first row is after the move, as `RowModel::move`.
  void move(uint64_t parentKey, int from, int count, int to) {
    Node* p = nodes.value(parentKey);
    if (!p || count <= 0) return;
    QModelIndex index = indexOf(p);
    int before = to > from ? to + count : to;
    if (!beginMoveRows(index, from, from + count - 1, index, before)) return;
    QList<Node*> moved = p->children.mid(from, count);
    p->children.remove(from, count);
    for (int i = 0; i < count; i++) p->children.insert(to + i, moved.at(i));
    renumber(p, qMin(from, to));
    endMoveRows();
  }

 private:
  static constexpr int KeyRole = Qt::UserRole;
  // `row`: where it is among its parent's children, kept as they change,
  // as the view asks for every row's parent's.
  struct Node {
    uint64_t key;
    QString text;
    Node* parent;
    QList<Node*> children;
    bool expandable;
    int row;
  };
  Node root{0, QString(), nullptr, {}, true, 0};
  QHash<uint64_t, Node*> nodes;

  Node* nodeOf(const QModelIndex& index) const {
    return index.isValid() ? static_cast<Node*>(index.internalPointer())
                           : const_cast<Node*>(&root);
  }
  QModelIndex indexOf(const Node* node) const {
    if (!node || node == &root) return QModelIndex();
    return createIndex(node->row, 0, const_cast<Node*>(node));
  }
  // The rows of `p`'s children from `from` on.
  static void renumber(Node* p, int from) {
    for (int i = from; i < p->children.size(); i++) p->children[i]->row = i;
  }
  void destroy(Node* node) {
    for (Node* child : node->children) destroy(child);
    if (nodes.value(node->key) == node) nodes.remove(node->key);
    delete node;
  }
};

// With GTK 4 in the process (an app built with both toolkits, mitsuami's
// `gtk-kde` feature), Qt's GTK 3 platform theme would load GTK 3 beside it:
// their symbols clash, and the theme hangs registering GTK's types. Qt
// picks that theme on the desktops in its own list below, and falls back
// to its GNOME theme, which links no GTK, where it can't load: that one
// takes its place. Whether it did.
static bool avoid_gtk3_theme() {
  using Version = unsigned (*)();
  auto version =
      reinterpret_cast<Version>(dlsym(RTLD_DEFAULT, "gtk_get_major_version"));
  if (!version || version() != 4) return false;
  const QString theme = qEnvironmentVariable("QT_QPA_PLATFORMTHEME");
  bool gtk3 = theme == "gtk3";
  if (theme.isEmpty()) {
    static const QStringList gtk_desktops = {
        "GNOME", "X-CINNAMON", "PANTHEON", "UNITY", "MATE", "XFCE", "LXDE"};
    for (const QString& desktop :
         qEnvironmentVariable("XDG_CURRENT_DESKTOP").split(':')) {
      if (desktop.toUpper() == "KDE") break;
      if (gtk_desktops.contains(desktop.toUpper())) {
        gtk3 = true;
        break;
      }
    }
  }
  if (gtk3) qputenv("QT_QPA_PLATFORMTHEME", "gnome");
  return gtk3;
}

// The font the GTK 3 theme read from GNOME's settings, which the GNOME
// theme doesn't. GIO and Pango came with GTK 4, and don't clash.
static QString gnome_font() {
  auto sym = [](const char* name) { return dlsym(RTLD_DEFAULT, name); };
  auto source_default = reinterpret_cast<void* (*)()>(
      sym("g_settings_schema_source_get_default"));
  auto lookup = reinterpret_cast<void* (*)(void*, const char*, int)>(
      sym("g_settings_schema_source_lookup"));
  auto schema_unref =
      reinterpret_cast<void (*)(void*)>(sym("g_settings_schema_unref"));
  auto settings_new =
      reinterpret_cast<void* (*)(const char*)>(sym("g_settings_new"));
  auto get_string = reinterpret_cast<char* (*)(void*, const char*)>(
      sym("g_settings_get_string"));
  auto object_unref = reinterpret_cast<void (*)(void*)>(sym("g_object_unref"));
  auto g_free = reinterpret_cast<void (*)(void*)>(sym("g_free"));
  if (!source_default || !lookup || !schema_unref || !settings_new ||
      !get_string || !object_unref || !g_free)
    return {};
  // g_settings_new aborts on a schema that isn't installed.
  void* source = source_default();
  void* schema =
      source ? lookup(source, "org.gnome.desktop.interface", 1) : nullptr;
  if (!schema) return {};
  schema_unref(schema);
  void* settings = settings_new("org.gnome.desktop.interface");
  char* value = get_string(settings, "font-name");
  QString font = QString::fromUtf8(value);
  g_free(value);
  object_unref(settings);
  return font;
}

// KDE apps' icons outside Plasma (KIconTheme::initTheme, before the
// application exists): Breeze, or the set the user chose in kdeglobals,
// drawn by KDE's icon engine, which Kirigami's desktop style looks icons
// up with; in Plasma the platform theme does it. Without it Kirigami took
// the desktop's icon theme, which lacks KDE's names (Adwaita has no
// `application-menu-symbolic`, the drawer's menu button), and showed
// "unknown" for them. Loaded at run time: the desktop style links the
// library, so it's there wherever that style is, and building needs none
// of KDE's headers.
static void init_kde_icons() {
  void* library = dlopen("libKF6IconThemes.so.6", RTLD_NOW | RTLD_GLOBAL);
  if (!library) return;
  auto init = reinterpret_cast<void (*)()>(
      dlsym(library, "_ZN10KIconTheme9initThemeEv"));
  if (init) init();
}

// Monospace text's size in points where the platform theme's isn't the
// desktop's, or 0: the GNOME theme's is Qt's own 9, the GTK 3 theme's the
// desktop font's. QML reads it as `mitsuamiFixedSize`.
static double g_fixed_size = 0;

static void use_gnome_font(const QString& font) {
  auto sym = [](const char* name) { return dlsym(RTLD_DEFAULT, name); };
  // "Cantarell 11", "Noto Sans Bold 10": Pango's syntax, read by Pango.
  auto from_string = reinterpret_cast<void* (*)(const char*)>(
      sym("pango_font_description_from_string"));
  auto family = reinterpret_cast<const char* (*)(void*)>(
      sym("pango_font_description_get_family"));
  auto size =
      reinterpret_cast<int (*)(void*)>(sym("pango_font_description_get_size"));
  auto weight = reinterpret_cast<int (*)(void*)>(
      sym("pango_font_description_get_weight"));
  auto free_description =
      reinterpret_cast<void (*)(void*)>(sym("pango_font_description_free"));
  if (font.isEmpty() || !from_string || !family || !size || !weight ||
      !free_description)
    return;
  void* description = from_string(font.toUtf8().constData());
  if (!description) return;
  if (family(description) && size(description) > 0) {
    QFont qfont(QString::fromUtf8(family(description)));
    // Pango's sizes are in 1024ths of a point; its weights, CSS's, as Qt 6's.
    qfont.setPointSizeF(size(description) / 1024.0);
    qfont.setWeight(static_cast<QFont::Weight>(weight(description)));
    QGuiApplication::setFont(qfont);
    g_fixed_size = qfont.pointSizeF();
  }
  free_description(description);
}

extern "C" {

// ------------------------------------------------------------ application

void mq_init(mq_callback callback) {
  g_callback = callback;
  static int argc = 1;
  static char name[] = "mitsuami";
  static char* argv[] = {name, nullptr};
  // A Qt app hosting mitsuami's windows (an embedded start) has its
  // application already, with its own style and its own say on quitting.
  auto* app = qobject_cast<QGuiApplication*>(QCoreApplication::instance());
  if (!app) {
    const QString font = avoid_gtk3_theme() ? gnome_font() : QString();
    init_kde_icons();
    // Kirigami apps use QApplication: the desktop style draws with QStyle.
    auto* ours = new QApplication(argc, argv);
    if (!font.isEmpty()) use_gnome_font(font);
    ours->setQuitOnLastWindowClosed(false);
    app = ours;
    // Outside Plasma no platform theme picks the widget style, and Qt
    // falls back to Fusion; KDE apps pick Breeze then (KStyleManager),
    // and so do we.
    const QString theme = qEnvironmentVariable("QT_QPA_PLATFORMTHEME");
    const bool plasma =
        theme.isEmpty()
            ? qEnvironmentVariable("XDG_CURRENT_DESKTOP").contains("KDE")
            : theme == "kde";
    if (!plasma && qEnvironmentVariableIsEmpty("QT_STYLE_OVERRIDE"))
      QApplication::setStyle("breeze");
    if (qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE"))
      QQuickStyle::setStyle("org.kde.desktop");
  }
  // Our windows' `mitsuamiFocused`: whether the window has the keyboard.
  // QML's `active` is also true for a focused window's transient parent,
  // and so for its siblings, and Qt's window shortcuts match by it.
  QObject::connect(
      app, &QGuiApplication::focusWindowChanged, app, [](QWindow* focus) {
        if (focus && focus->type() != Qt::Popup && focus->type() != Qt::ToolTip)
          g_last_focus = focus;
        for (QWindow* window : QGuiApplication::allWindows()) {
          if (window->metaObject()->indexOfProperty("mitsuamiFocused") >= 0) {
            window->setProperty("mitsuamiFocused", window == focus);
          }
        }
      });
  // The application made above lives as long as the process, as Qt's
  // instance(): the analyzer takes it for a leak here.
  // NOLINTNEXTLINE(clang-analyzer-cplusplus.NewDeleteLeaks)
  g_main_thread = QThread::currentThread();
  g_engine = new QQmlEngine();
  g_engine->rootContext()->setContextProperty("mitsuamiFixedSize",
                                              g_fixed_size);
  // What Kirigami's theme gives as `fixedWidthFont`, from 6.14.
  g_engine->rootContext()->setContextProperty(
      "mitsuamiFixedFont", QFontDatabase::systemFont(QFontDatabase::FixedFont));
  g_pixels = new PixelsProvider();
  g_engine->addImageProvider(QStringLiteral("mitsuami"), g_pixels);
  (void)&g_exit_sentinel;
}

int32_t mq_is_exiting(void) { return g_exiting; }

int32_t mq_is_initialized(void) { return g_engine != nullptr; }

// Also deletes what was deleted "later": outside a running loop, Qt
// wouldn't.
void mq_process_events(void) {
  QCoreApplication::processEvents(QEventLoop::AllEvents);
  QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
}

void mq_exec(void) { QCoreApplication::exec(); }

// Turns the loop from outside, as a host's own loop does: what's ready,
// after waiting up to `timeout_ms` for something (0: not at all, -1: as
// long as it takes). Whether anything was handled.
int32_t mq_pump(int32_t timeout_ms) {
  auto* dispatcher = QAbstractEventDispatcher::instance(g_main_thread);
  if (!dispatcher) return 0;
  bool any = false;
  if (timeout_ms != 0) {
    bool expired = false;
    QTimer timer;
    timer.setSingleShot(true);
    timer.setTimerType(Qt::PreciseTimer);
    QObject::connect(&timer, &QTimer::timeout,
                     [&expired]() { expired = true; });
    if (timeout_ms > 0) timer.start(timeout_ms);
    dispatcher->processEvents(QEventLoop::AllEvents |
                              QEventLoop::WaitForMoreEvents);
    any = !expired;
  }
  if (dispatcher->processEvents(QEventLoop::AllEvents)) any = true;
  QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
  return any;
}

void mq_quit(void) { QCoreApplication::quit(); }

// The app can't run: a modal QMessageBox of its own, as KMessageBox::error
// shows one, whose nested loop returns when it's dismissed. The title is
// its main text and the message its informative text, as GTK's message
// and detail and AppKit's message and informative text: Plasma may show
// no title bar text on a dialog, so a title only there went unseen.
void mq_fatal_error(const char* title, const char* message) {
  // A message box needs a QApplication; a host's QGuiApplication (an
  // embedded start) gets it in its log instead.
  if (!qobject_cast<QApplication*>(QCoreApplication::instance())) {
    qCritical("%s: %s", title, message);
    return;
  }
  QMessageBox box(QMessageBox::Critical, QString::fromUtf8(title),
                  QString::fromUtf8(title), QMessageBox::Ok);
  box.setInformativeText(QString::fromUtf8(message));
  box.setObjectName("mitsuamiFatalError");
  box.exec();
}

// Tests: what the last fatal error accepted by
// `mq_test_accept_next_fatal_error` showed.
static QString g_fatal_title, g_fatal_message;
static bool g_fatal_accepted = false;

// A timer that accepts the next fatal error once it's on screen, as its OK
// button does: the test is blocked in its nested loop until then.
void mq_test_accept_next_fatal_error(void) {
  g_fatal_accepted = false;
  auto* timer = new QTimer(qApp);
  QObject::connect(timer, &QTimer::timeout, timer, [timer]() {
    for (QWidget* widget : QApplication::topLevelWidgets()) {
      auto* box = qobject_cast<QMessageBox*>(widget);
      if (!box || box->objectName() != "mitsuamiFatalError" ||
          !box->isVisible())
        continue;
      // What the box shows in itself: Plasma may show no title bar text.
      g_fatal_title = box->text();
      g_fatal_message = box->informativeText();
      g_fatal_accepted = true;
      timer->deleteLater();
      box->accept();
      return;
    }
  });
  timer->start(10);
}

int32_t mq_test_accepted_fatal_error(char** title, char** message) {
  if (!g_fatal_accepted) return 0;
  *title = dup(g_fatal_title);
  *message = dup(g_fatal_message);
  return 1;
}

void mq_watch_loop(uint64_t key) {
  QObject::connect(QAbstractEventDispatcher::instance(g_main_thread),
                   &QAbstractEventDispatcher::aboutToBlock,
                   [key]() { call(key, MQ_BEFORE_WAIT); });
}

static bool g_keep_session = false;

void mq_keep_session(void) { g_keep_session = true; }

// Qt 6 closes no windows when the session ends: the app's Quit runs in
// the callback, and a window left open cancels the logout, as KDE apps with
// unsaved work cancel it. Cancelling needs the session manager's leave to
// interact.
void mq_watch_session_end(uint64_t key) {
  QObject::connect(
      qGuiApp, &QGuiApplication::commitDataRequest, qGuiApp,
      [key](QSessionManager& manager) {
        g_keep_session = false;
        call(key, MQ_SIGNAL);
        if (g_keep_session && manager.allowsInteraction()) {
          manager.cancel();
          manager.release();
        }
      },
      Qt::DirectConnection);
}

// Thread-safe: the loop turns, and says so before it sleeps again.
void mq_wake(void) {
  if (auto* dispatcher = QAbstractEventDispatcher::instance(g_main_thread))
    dispatcher->wakeUp();
}

QObject* mq_timer_new(uint64_t key) {
  auto* timer = new QTimer();
  timer->setSingleShot(true);
  timer->setTimerType(Qt::PreciseTimer);
  QObject::connect(timer, &QTimer::timeout, [key]() { call(key, MQ_TIMER); });
  return timer;
}

void mq_timer_start(QObject* timer, int32_t ms) {
  static_cast<QTimer*>(timer)->start(ms);
}
void mq_timer_stop(QObject* timer) { static_cast<QTimer*>(timer)->stop(); }

void mq_set_app_font(const char* family, double point_size) {
  QFont font(QString::fromUtf8(family));
  font.setPointSizeF(point_size);
  QGuiApplication::setFont(font);
  // The tests' font: whatever the desktop's was, the theme's monospace.
  g_engine->rootContext()->setContextProperty("mitsuamiFixedSize", 0.0);
}

// The application palette from a color scheme, as KColorScheme's
// `createApplicationPalette` maps its groups to roles, without its colour
// effects: Qt derives the shades and the disabled group's text from the
// button and window colours. In a Plasma session the platform theme sets
// it; tests run on Qt's offscreen platform, which doesn't, and KDE's icon
// loader colours buttons' symbolic icons from it.
static QPalette palette_of(const QString& path) {
  QSettings scheme(path, QSettings::IniFormat);
  auto color = [&](const char* group, const char* key) {
    const QStringList rgb =
        scheme
            .value(QStringLiteral("Colors:%1/%2")
                       .arg(QLatin1String(group), QLatin1String(key)))
            .toStringList();
    return rgb.size() >= 3
               ? QColor(rgb[0].toInt(), rgb[1].toInt(), rgb[2].toInt())
               : QColor();
  };
  QPalette palette(color("Button", "BackgroundNormal"),
                   color("Window", "BackgroundNormal"));
  for (auto group :
       {QPalette::Active, QPalette::Inactive, QPalette::Disabled}) {
    palette.setColor(group, QPalette::Window,
                     color("Window", "BackgroundNormal"));
    palette.setColor(group, QPalette::Base, color("View", "BackgroundNormal"));
    palette.setColor(group, QPalette::AlternateBase,
                     color("View", "BackgroundAlternate"));
    palette.setColor(group, QPalette::Button,
                     color("Button", "BackgroundNormal"));
    palette.setColor(group, QPalette::Highlight,
                     color("Selection", "BackgroundNormal"));
#if QT_VERSION >= QT_VERSION_CHECK(6, 6, 0)
    // Breeze's folders and accented icons take it (KF6 maps it so).
    palette.setColor(group, QPalette::Accent,
                     color("Selection", "BackgroundNormal"));
#endif
    palette.setColor(group, QPalette::ToolTipBase,
                     color("Tooltip", "BackgroundNormal"));
    palette.setColor(group, QPalette::ToolTipText,
                     color("Tooltip", "ForegroundNormal"));
    palette.setColor(group, QPalette::Link, color("View", "ForegroundLink"));
    palette.setColor(group, QPalette::LinkVisited,
                     color("View", "ForegroundVisited"));
    if (group == QPalette::Disabled) continue;
    palette.setColor(group, QPalette::WindowText,
                     color("Window", "ForegroundNormal"));
    palette.setColor(group, QPalette::Text, color("View", "ForegroundNormal"));
    palette.setColor(group, QPalette::ButtonText,
                     color("Button", "ForegroundNormal"));
    palette.setColor(group, QPalette::HighlightedText,
                     color("Selection", "ForegroundNormal"));
    palette.setColor(group, QPalette::PlaceholderText,
                     color("View", "ForegroundInactive"));
  }
  return palette;
}

// What KDE apps' color scheme menus do (KColorSchemeManager): Kirigami's
// desktop theme reads the scheme at this path, and rereads it when the
// application palette changes, which is the scheme's. Styles cache what
// they draw by its shape, not its colours (Breeze's alternate list rows
// kept the last scheme's): the cache goes with the scheme.
void mq_set_color_scheme(const char* path) {
  qApp->setProperty("KDE_COLOR_SCHEME_PATH", QString::fromUtf8(path));
  QPalette palette = palette_of(QString::fromUtf8(path));
  // A palette that differs, so the change is delivered even when the
  // scheme is the same. A bit flips rather than the colour drifting:
  // lightening it each time reaches white, and from then on the palette
  // doesn't change.
  if (palette == QGuiApplication::palette()) {
    QColor tip = palette.color(QPalette::ToolTipBase);
    tip.setBlue(tip.blue() ^ 1);
    palette.setColor(QPalette::ToolTipBase, tip);
  }
  QGuiApplication::setPalette(palette);
  QPixmapCache::clear();
}

double mq_device_pixel_ratio(void) { return qApp->devicePixelRatio(); }

// ---------------------------------------------------------------- objects

// With `cache`, one component per distinct QML text, compiled once: the
// backend's own snippets, a fixed set. Apps' QML (C's mimiLoadQmlROP) can
// be new each time, so it's compiled for the one object and let go. With
// a parent item, it's the object's `parent` from the start: popups
// (drawers, dialogs) evaluate bindings on their parent as they're created.
QObject* mq_load_in(const char* qml, QObject* parent, bool cache,
                    char** error) {
  QString text = QString::fromUtf8(qml);
  std::unique_ptr<QQmlComponent> once;
  QQmlComponent* component = cache ? g_components.value(text) : nullptr;
  if (!component) {
    component = new QQmlComponent(g_engine);
    component->setData(text.toUtf8(), QUrl());
    if (cache)
      g_components.insert(text, component);
    else
      once.reset(component);
  }
  auto* parentItem = qobject_cast<QQuickItem*>(parent);
  QObject* object =
      parentItem
          ? component->createWithInitialProperties(
                {{QStringLiteral("parent"), QVariant::fromValue(parentItem)}})
          : component->create();
  if (!object) {
    if (error) *error = dup(component->errorString());
    return nullptr;
  }
  QQmlEngine::setObjectOwnership(object, QQmlEngine::CppOwnership);
  return object;
}

QObject* mq_load(const char* qml, char** error) {
  return mq_load_in(qml, nullptr, true, error);
}

void mq_destroy(QObject* object) { delete object; }
void mq_delete_later(QObject* object) { object->deleteLater(); }

QObject* mq_find_child(QObject* object, const char* name) {
  return object->findChild<QObject*>(QString::fromUtf8(name));
}

// Every named descendant, in one pass: looking each up by name walks the
// tree again.
void mq_named_children(QObject* object, mq_named_callback visit,
                       void* context) {
  for (QObject* child : object->findChildren<QObject*>()) {
    QString name = child->objectName();
    if (!name.isEmpty()) visit(context, name.toUtf8().constData(), child);
  }
}

// A descendant (QObject child) whose property reads as `value`.
QObject* mq_find_by_str(QObject* object, const char* property,
                        const char* value) {
  QString wanted = QString::fromUtf8(value);
  for (QObject* child : object->findChildren<QObject*>())
    if (child->property(property).toString() == wanted) return child;
  return nullptr;
}

void mq_set_parent_item(QObject* item, QObject* parent, int32_t index) {
  auto* child = qobject_cast<QQuickItem*>(item);
  auto* host = qobject_cast<QQuickItem*>(parent);
  if (!child) return;
  child->setParentItem(host);
  if (!host) return;
  // Children are in stacking order; the newest is last.
  QList<QQuickItem*> children = host->childItems();
  if (index >= 0 && index < children.size() - 1)
    child->stackBefore(children[index]);
}

int32_t mq_child_count(QObject* item) {
  auto* quick = qobject_cast<QQuickItem*>(item);
  return quick ? quick->childItems().size() : 0;
}

QObject* mq_child_at(QObject* item, int32_t index) {
  auto* quick = qobject_cast<QQuickItem*>(item);
  return quick ? quick->childItems().value(index) : nullptr;
}

bool mq_has_context(QObject* object) {
  QQmlContext* context = QQmlEngine::contextForObject(object);
  return context && context->isValid();
}

// Items only, here and below: a native view or custom render can be any
// object the app made, and only items have a place, a scene or focus.
void mq_set_geometry(QObject* item, double x, double y, double w, double h) {
  auto* quick = qobject_cast<QQuickItem*>(item);
  if (!quick) return;
  quick->setPosition(QPointF(x, y));
  quick->setSize(QSizeF(w, h));
}

// A frame, drawn now rather than at the render loop's next tick, as tests
// don't wait for one: it polishes until nothing asks to be (a layout
// polished late changes what an earlier one saw) and syncs the scene. A
// table view whose rows moved took a frame to move them: polishing alone,
// however many times, left them where they were.
void mq_polish_items(QObject* window) {
  auto* quick = qobject_cast<QQuickWindow*>(window);
  if (!quick) return;
  (void)quick->grabWindow();
}

void mq_map_to_scene(QObject* item, double* x, double* y) {
  auto* quick = qobject_cast<QQuickItem*>(item);
  if (!quick) return;
  QPointF p = quick->mapToScene(QPointF(*x, *y));
  *x = p.x();
  *y = p.y();
}

int32_t mq_invoke(QObject* object, const char* method) {
  return QMetaObject::invokeMethod(object, method, Qt::DirectConnection) ? 1
                                                                         : 0;
}

void mq_select_text(QObject* object, int32_t start, int32_t end) {
  QMetaObject::invokeMethod(object, "select", Qt::DirectConnection,
                            Q_ARG(int, start), Q_ARG(int, end));
}

void mq_set_node(QObject* object, uint64_t node) {
  object->setProperty("_mitsuamiNode", QVariant::fromValue<quint64>(node));
}

// The nearest item up the tree that stands for a node: composite controls
// put focus on inner items.
uint64_t mq_node_of(QObject* object) {
  for (auto* item = qobject_cast<QQuickItem*>(object); item;
       item = item->parentItem()) {
    QVariant node = item->property("_mitsuamiNode");
    if (node.isValid()) return node.toULongLong();
  }
  return 0;
}

// ------------------------------------------------------------- properties

void mq_set_str(QObject* o, const char* name, const char* value) {
  o->setProperty(name, QString::fromUtf8(value));
}
char* mq_get_str(QObject* o, const char* name) {
  return dup(o->property(name).toString());
}
void mq_free(char* s) { free(s); }
void mq_set_bool(QObject* o, const char* name, int32_t value) {
  o->setProperty(name, value != 0);
}
int32_t mq_get_bool(QObject* o, const char* name) {
  return o->property(name).toBool();
}
void mq_set_real(QObject* o, const char* name, double value) {
  o->setProperty(name, value);
}
double mq_get_real(QObject* o, const char* name) {
  return o->property(name).toDouble();
}
void mq_set_int(QObject* o, const char* name, int32_t value) {
  o->setProperty(name, value);
}
int32_t mq_get_int(QObject* o, const char* name) {
  return o->property(name).toInt();
}
void mq_set_object(QObject* o, const char* name, QObject* value) {
  o->setProperty(name, QVariant::fromValue<QObject*>(value));
}
QObject* mq_get_object(QObject* o, const char* name) {
  return o->property(name).value<QObject*>();
}

void mq_set_str_list(QObject* o, const char* name, const char* const* items,
                     int32_t count) {
  QStringList list;
  for (int i = 0; i < count; i++) list << QString::fromUtf8(items[i]);
  o->setProperty(name, list);
}

char* mq_get_str_list(QObject* o, const char* name) {
  return dup(o->property(name).toStringList().join('\n'));
}

void mq_set_url(QObject* o, const char* name, const char* url) {
  o->setProperty(name, QUrl::fromEncoded(url));
}

// A url or list of urls, those of local files, one per line and encoded: a
// path as Qt's text loses the bytes of a name that isn't UTF-8.
char* mq_get_paths(QObject* o, const char* name) {
  QVariant value = o->property(name);
  QStringList urls;
  auto add = [&urls](const QUrl& url) {
    if (url.isLocalFile() && !url.path().isEmpty())
      urls << "file://" + url.path(QUrl::FullyEncoded);
  };
  if (value.canConvert<QList<QUrl>>())
    for (const QUrl& url : value.value<QList<QUrl>>()) add(url);
  else if (value.canConvert<QUrl>())
    add(value.toUrl());
  return dup(urls.join('\n'));
}

// A font property's size in logical pixels.
double mq_font_px(QObject* o, const char* name) {
  QFont font = o->property(name).value<QFont>();
  if (font.pixelSize() > 0) return font.pixelSize();
  return font.pointSizeF() * 96.0 / 72.0;
}

// ------------------------------------------------------ events and input

static Receiver* connect_receiver(QObject* object, const char* signal,
                                  uint64_t key, bool once) {
  // String-based: QML controls' signals live on private types.
  QByteArray sig = QByteArray("2") + signal;
  if (object->metaObject()->indexOfSignal(
          QMetaObject::normalizedSignature(signal)) < 0)
    return nullptr;
  // A child of `object`, which deletes it, as QObject's children are.
  auto* receiver = new Receiver(object, key, once);
  if (!QObject::connect(object, sig.constData(), receiver, SLOT(fire()))) {
    delete receiver;
    return nullptr;
  }
  return receiver;
}

int32_t mq_connect(QObject* object, const char* signal, uint64_t key) {
  // The receiver is the object's child, which deletes it.
  // NOLINTNEXTLINE(clang-analyzer-cplusplus.NewDeleteLeaks)
  return connect_receiver(object, signal, key, false) ? 1 : 0;
}

int32_t mq_connect_once(QObject* object, const char* signal, uint64_t key) {
  // The receiver is the object's child, which deletes it.
  // NOLINTNEXTLINE(clang-analyzer-cplusplus.NewDeleteLeaks)
  return connect_receiver(object, signal, key, true) ? 1 : 0;
}

QObject* mq_connect_receiver(QObject* object, const char* signal,
                             uint64_t key) {
  return connect_receiver(object, signal, key, false);
}

// Later: the receiver may be the one firing now.
void mq_disconnect(QObject* receiver) {
  if (receiver->parent())
    QObject::disconnect(receiver->parent(), nullptr, receiver, nullptr);
  receiver->deleteLater();
}

void mq_set_gone_callback(mq_gone_callback callback) { g_gone = callback; }

// Reported even while the process exits (`g_exiting`): a handle must never
// outlive its object. Rust only touches its thread-locals' if they're there.
void mq_watch_gone(QObject* object) {
  QObject::connect(object, &QObject::destroyed, [](QObject* gone) {
    if (g_gone) g_gone(gone);
  });
}

void mq_watch_close(QObject* window, uint64_t key) {
  window->installEventFilter(new CloseFilter(window, key));
}

QObject* mq_focus_item(QObject* window) {
  auto* quick = qobject_cast<QQuickWindow*>(window);
  return quick ? quick->activeFocusItem() : nullptr;
}

QObject* mq_key_filter_new(QObject* item, uint64_t key) {
  auto* filter = new KeyFilter(item, key);
  item->installEventFilter(filter);
  return filter;
}

void mq_key_filter_set(QObject* filter, const int32_t* keys,
                       const int32_t* modifiers, int32_t count) {
  auto* f = static_cast<KeyFilter*>(filter);
  f->keys.clear();
  for (int i = 0; i < count; i++)
    f->keys.append({keys[i], qt_modifiers(modifiers[i])});
}

void mq_force_focus(QObject* item) {
  if (auto* quick = qobject_cast<QQuickItem*>(item))
    quick->forceActiveFocus(Qt::OtherFocusReason);
}

void mq_set_tab_order(QObject* window, QObject* const* items, int32_t count) {
  auto* quick = qobject_cast<QQuickWindow*>(window);
  auto* filter = static_cast<TabOrder*>(
      quick->property("_mitsuamiTabOrder").value<QObject*>());
  if (!filter) {
    filter = new TabOrder(quick);
    quick->installEventFilter(filter);
    quick->setProperty("_mitsuamiTabOrder",
                       QVariant::fromValue<QObject*>(filter));
  }
  filter->order.clear();
  for (int i = 0; i < count; i++)
    filter->order.append(qobject_cast<QQuickItem*>(items[i]));
}

// What a screen reader does: the item's accessible action by name
// ("Press", "Toggle", "Increase", …). 0 when done, negative when the item
// has no such action.
int32_t mq_a11y_action(QObject* item, const char* action) {
  QAccessibleInterface* iface = QAccessible::queryAccessibleInterface(item);
  if (!iface) return -1;
  QAccessibleActionInterface* actions = iface->actionInterface();
  if (!actions) return -2;
  QString name = QString::fromUtf8(action);
  if (!actions->actionNames().contains(name)) return -3;
  actions->doAction(name);
  return 0;
}

// Qt Gui's, exported for QTest (qtestkeyboard.h declares it the same way):
// offers a key to the shortcuts, as Qt does with the platform's keys.
// And QTest's friend of QEvent (qtestspontaneevent.h), which marks a key
// as the platform's, as QTest's are: Qt Quick offers a key that isn't to
// the shortcuts again as it's pressed, and only through the focused item,
// so an item round it that takes the key (a node's keys) never saw that
// offer, and a dialog's Escape closed it.
extern "C++" {
QT_BEGIN_NAMESPACE
Q_GUI_EXPORT bool qt_sendShortcutOverrideEvent(QObject* o, ulong timestamp,
                                               int k,
                                               Qt::KeyboardModifiers mods,
                                               const QString& text,
                                               bool autorep, ushort count);
class QSpontaneKeyEvent {
 public:
  static inline void setSpontaneous(QEvent* ev) { ev->setSpontaneous(); }
};
QT_END_NAMESPACE
}

// A real key press and release, delivered to the window's focused item.
// Shortcuts get it first, as QTest's do: a shortcut that takes it is all
// the key does. 1 when a shortcut or an item took it.
int32_t mq_key(QObject* window, int32_t key, int32_t flags, const char* text) {
  auto* quick = qobject_cast<QQuickWindow*>(window);
  Qt::KeyboardModifiers modifiers = qt_modifiers(flags);
  QString t = QString::fromUtf8(text);
  if (qt_sendShortcutOverrideEvent(quick, 0, key, modifiers, t, false, 1))
    return 1;
  QKeyEvent press(QEvent::KeyPress, key, modifiers, t);
  QKeyEvent release(QEvent::KeyRelease, key, modifiers, t);
  QSpontaneKeyEvent::setSpontaneous(&press);
  QSpontaneKeyEvent::setSpontaneous(&release);
  // A key event starts accepted, and with no focused item nothing reads
  // it: not taken, rather than taken by nobody.
  bool focused = quick->activeFocusItem() != nullptr;
  press.setAccepted(false);
  // As QTest sends them: `sendEvent` would make them not the platform's.
  qApp->notify(quick, &press);
  bool taken = focused && press.isAccepted();
  qApp->notify(quick, &release);
  return taken ? 1 : 0;
}

// A real primary-button click at a point of the window's scene.
void mq_click(QObject* window, double x, double y) {
  auto* quick = qobject_cast<QQuickWindow*>(window);
  QPointF local(x, y), global = quick->mapToGlobal(local);
  QMouseEvent press(QEvent::MouseButtonPress, local, global, Qt::LeftButton,
                    Qt::LeftButton, Qt::NoModifier);
  QCoreApplication::sendEvent(quick, &press);
  // Made once the press is over: the pointer's state is its device's, which
  // making an event changes. Made before, the item that took the press never
  // got the release on Qt before 6.11.
  QMouseEvent release(QEvent::MouseButtonRelease, local, global, Qt::LeftButton,
                      Qt::NoButton, Qt::NoModifier);
  QCoreApplication::sendEvent(quick, &release);
}

// ------------------------------------------------- drawn items and capture

QObject* mq_drawn_new(uint64_t key) { return new DrawnItem(key); }

void mq_drawn_set_ops(QObject* item, const float* ops, int32_t count) {
  static_cast<DrawnItem*>(item)->setOps(ops, count);
}

// Renders the window's scene now, and crops it to a rect of it (logical
// units); a negative width takes all of it.
int32_t mq_grab(QObject* window, double x, double y, double w, double h,
                uint8_t** rgba, int32_t* width, int32_t* height,
                double* scale) {
  auto* quick = qobject_cast<QQuickWindow*>(window);
  if (!quick) return 0;
  QImage image = quick->grabWindow();
  if (image.isNull()) return 0;
  double dpr = image.devicePixelRatio();
  if (w >= 0)
    image = image.copy(QRect(qRound(x * dpr), qRound(y * dpr), qRound(w * dpr),
                             qRound(h * dpr)));
  image = image.convertToFormat(QImage::Format_RGBA8888);
  *width = image.width();
  *height = image.height();
  *scale = dpr;
  *rgba = static_cast<uint8_t*>(malloc(size_t(*width) * *height * 4 + 1));
  for (int row = 0; row < *height; row++)
    memcpy(*rgba + size_t(row) * *width * 4, image.constScanLine(row),
           size_t(*width) * 4);
  return 1;
}

void mq_free_pixels(uint8_t* rgba) { free(rgba); }

void mq_pixels_set(uint64_t key, const uint8_t* rgba, int32_t width,
                   int32_t height) {
  // A deep copy: the QImage must not point into Rust's buffer.
  QImage image(rgba, width, height, qsizetype(width) * 4,
               QImage::Format_RGBA8888);
  g_pixels->set(key, image.copy());
}

void mq_pixels_remove(uint64_t key) {
  if (g_pixels) g_pixels->remove(key);
}

void mq_set_url_str(QObject* o, const char* name, const char* url) {
  o->setProperty(name, QUrl(QString::fromUtf8(url)));
}

// -------------------------------------------------------------- clipboard

// ------------------------------------------------------------ app info

// As KDE apps do (KAboutData): the desktop file name is the id, and the
// icon the theme's of that name, which the app's package installs.
void mq_set_app_info(const char* id, const char* name, const uint8_t* icon,
                     int32_t icon_len) {
  if (id) QGuiApplication::setDesktopFileName(QString::fromUtf8(id));
  if (name) QGuiApplication::setApplicationDisplayName(QString::fromUtf8(name));
  QIcon image;
  QPixmap pixmap;
  if (icon && pixmap.loadFromData(icon, uint(icon_len))) image = QIcon(pixmap);
  if (id) {
    QGuiApplication::setWindowIcon(
        QIcon::fromTheme(QString::fromUtf8(id), image));
  } else if (!image.isNull()) {
    QGuiApplication::setWindowIcon(image);
  }
}

char* mq_app_id(void) { return dup(QGuiApplication::desktopFileName()); }

char* mq_app_name(void) {
  return dup(QGuiApplication::applicationDisplayName());
}

int32_t mq_window_icon(QObject* window, char** name, int32_t* width,
                       int32_t* height) {
  auto* w = qobject_cast<QWindow*>(window);
  const QIcon icon = w ? w->icon() : QGuiApplication::windowIcon();
  if (icon.isNull()) return 0;
  *name = icon.name().isEmpty() ? nullptr : dup(icon.name());
  QSize largest;
  for (const QSize& size : icon.availableSizes())
    if (size.width() * size.height() > largest.width() * largest.height())
      largest = size;
  *width = largest.width();
  *height = largest.height();
  return 1;
}

char* mq_clipboard_text(void) {
  const QMimeData* data = QGuiApplication::clipboard()->mimeData();
  if (!data || !data->hasText()) return nullptr;
  return dup(data->text());
}

void mq_set_clipboard_text(const char* text) {
  QGuiApplication::clipboard()->setText(QString::fromUtf8(text));
}

// The freedesktop.org trash, with the .trashinfo Dolphin restores from.
char* mq_trash(const char* path) {
  QFile file(QString::fromUtf8(path));
  if (file.moveToTrash()) return nullptr;
  return dup(file.errorString());
}

// File icons' loads in progress, and the pool they run in, made once and
// never deleted: the pool's destructor would wait for loads at exit.
static std::atomic<int> g_icon_loads = 0;
static QThreadPool* icon_pool() {
  static QThreadPool* pool = new QThreadPool();
  return pool;
}

// What Dolphin shows without a thumbnail: the MIME type's icon, found by
// name and content, and its generic one for themes without it. Found on a
// pool thread, as Dolphin finds types in the background: it stats the
// file and may read its first bytes, which on a network mount can take
// seconds. The names go to the icon's `source` and `fallback` on the main
// thread, unless it's gone or was given another file since.
void mq_file_icon(QObject* icon, const char* path) {
  const quint64 serial = icon->property("_mitsuamiIconLoad").toULongLong() + 1;
  icon->setProperty("_mitsuamiIconLoad", serial);
  QPointer<QObject> target(icon);
  QString file = QString::fromUtf8(path);
  g_icon_loads++;
  icon_pool()->start([target, serial, file]() {
    // QMimeDatabase is thread-safe.
    QMimeType type = QMimeDatabase().mimeTypeForFile(file);
    QString name = type.iconName(), generic = type.genericIconName();
    if (g_exiting) return;
    QMetaObject::invokeMethod(
        qApp,
        [target, serial, name, generic]() {
          g_icon_loads--;
          if (!target ||
              target->property("_mitsuamiIconLoad").toULongLong() != serial)
            return;
          target->setProperty("fallback", generic);
          target->setProperty("source", name);
        },
        Qt::QueuedConnection);
  });
}

// What Dolphin shows for a file it hasn't read (an archive's contents):
// the MIME type of its name alone, or a plain folder's. Nothing is read,
// so it's set now, and a load still on its way for an earlier file is
// dropped.
void mq_file_icon_by_name(QObject* icon, const char* path, int32_t folder) {
  icon->setProperty("_mitsuamiIconLoad",
                    icon->property("_mitsuamiIconLoad").toULongLong() + 1);
  QMimeDatabase db;
  QMimeType type =
      folder ? db.mimeTypeForName(QStringLiteral("inode/directory"))
             : db.mimeTypeForFile(QFileInfo(QString::fromUtf8(path)).fileName(),
                                  QMimeDatabase::MatchExtension);
  icon->setProperty("fallback", type.genericIconName());
  icon->setProperty("source", type.iconName());
}

int32_t mq_file_icon_loads(void) { return g_icon_loads; }

void mq_add_icon_fallback_path(const char* path) {
  QStringList paths = QIcon::fallbackSearchPaths();
  const QString dir = QString::fromUtf8(path);
  if (!paths.contains(dir)) QIcon::setFallbackSearchPaths(paths << dir);
}

// Files dragged over a DropArea, or dropped on it, for tests: the events a
// real drag's end as, with the data one carries, sent to the area itself,
// as one that has no size is never under a pointer.
void mq_drag_files(QObject* area, const char* uris, int32_t drop) {
  auto* item = static_cast<QQuickItem*>(area);
  QMimeData data;
  data.setData("text/uri-list", uris);
  const QPointF at(item->width() / 2, item->height() / 2);
  // A drop is of what's over the area already, if something is.
  if (item->property("containsDrag").toBool() && !drop) mq_drag_leave(area);
  if (!item->property("containsDrag").toBool()) {
    // Newer Qt has one that takes a QPointF, which the oldest here hasn't.
    QT_WARNING_PUSH
    QT_WARNING_DISABLE_DEPRECATED
    QDragEnterEvent enter(at.toPoint(), Qt::CopyAction, &data, Qt::LeftButton,
                          Qt::NoModifier);
    QT_WARNING_POP
    QCoreApplication::sendEvent(item, &enter);
  }
  // Refused, a platform drops nothing.
  if (!drop || !item->property("containsDrag").toBool()) return;
  QDropEvent dropped(at, Qt::CopyAction, &data, Qt::LeftButton, Qt::NoModifier);
  QCoreApplication::sendEvent(item, &dropped);
}

void mq_drag_leave(QObject* area) {
  QDragLeaveEvent leave;
  QCoreApplication::sendEvent(area, &leave);
}

// kde-open (or xdg-open, or the portal), as KDE apps open files and links.
int32_t mq_open_url(const char* url) {
  return QDesktopServices::openUrl(QUrl(QString::fromUtf8(url)));
}

// ------------------------------------------------------------ locale

static QLocale locale_named(const char* name) {
  return name ? QLocale(QString::fromUtf8(name)) : QLocale::system();
}

char* mq_ui_languages(const char* locale) {
  return dup(locale_named(locale).uiLanguages().join(QLatin1Char('\n')));
}

// Qt has no minimum of integer digits: the integer part gets the locale's
// zeros in front, grouped with it, as mitsuami's own formatter and Intl
// do. `plain` is the number without its sign, as Qt wrote it.
static QString zero_padded(const QLocale& l, const QString& plain,
                           int32_t digits, bool grouping) {
  const QString zero = l.zeroDigit();  // Some locales' digits take two units.
  const QString separator = l.groupSeparator();
  qsizetype point = plain.indexOf(l.decimalPoint());
  if (point < 0) point = plain.size();
  QString integer = plain.left(point);
  if (grouping && !separator.isEmpty()) integer.remove(separator);
  const qsizetype shown = integer.size() / zero.size();
  if (shown >= digits) return plain;
  integer.prepend(zero.repeated(digits - shown));
  if (!grouping || separator.isEmpty()) return integer + plain.mid(point);
  // Qt doesn't say where its groups break: a number as long, written by
  // Qt, does. Powers of ten up to 1e22 are exact in a double.
  const QStringList groups =
      l.toString(std::pow(10.0, digits - 1), 'f', 0).split(separator);
  QStringList grouped;
  qsizetype at = 0;
  for (const QString& group : groups) {
    grouped << integer.mid(at, group.size());
    at += group.size();
  }
  return grouped.join(separator) + plain.mid(point);
}

char* mq_format_number(const char* locale, double value, int32_t decimals,
                       int32_t grouping, int32_t integer_digits,
                       const char* currency) {
  QLocale l = locale_named(locale);
  l.setNumberOptions(grouping ? QLocale::DefaultNumberOptions
                              : QLocale::OmitGroupSeparator);
  QString text = currency ? l.toCurrencyString(
                                value, QString::fromUtf8(currency), decimals)
                          : l.toString(value, 'f', decimals);
  if (integer_digits > 1) {
    // The sign and the currency stay where Qt put them.
    const QString plain = l.toString(std::abs(value), 'f', decimals);
    const qsizetype at = text.indexOf(plain);
    if (at >= 0)
      text.replace(at, plain.size(),
                   zero_padded(l, plain, integer_digits, grouping));
  }
  return dup(text);
}

char* mq_format_date_time(const char* locale, int64_t msecs, int32_t date,
                          int32_t time, int32_t utc) {
  QLocale l = locale_named(locale);
  QDateTime at = utc ? QDateTime::fromMSecsSinceEpoch(msecs, QTimeZone::utc())
                     : QDateTime::fromMSecsSinceEpoch(msecs);
  auto type = [](int32_t style) {
    return style == 2 ? QLocale::LongFormat : QLocale::ShortFormat;
  };
  if (date && time) return dup(l.toString(at, type(date > time ? date : time)));
  if (time) return dup(l.toString(at.time(), type(time)));
  return dup(l.toString(at.date(), type(date)));
}

// As KDE apps' ECMQmLoader does: Qt's own strings (its dialogs' buttons,
// text fields' menus) in the app's language, not only the system's.
void mq_set_app_locale(const char* language, int32_t rtl) {
  static QTranslator* translator = nullptr;
  if (translator) {
    QCoreApplication::removeTranslator(translator);
    delete translator;
    translator = nullptr;
  }
  auto* loaded = new QTranslator();
  if (loaded->load(QLocale(QString::fromUtf8(language)), QStringLiteral("qt"),
                   QStringLiteral("_"),
                   QLibraryInfo::path(QLibraryInfo::TranslationsPath))) {
    QCoreApplication::installTranslator(loaded);
    translator = loaded;
  } else {
    delete loaded;
  }
  QGuiApplication::setLayoutDirection(rtl ? Qt::RightToLeft : Qt::LeftToRight);
}

// `LayoutMirroring` is an attached property: set by name, through the
// item's context, which imports QtQuick. Its children inherit it, so a
// control's own parts (a spin box's field) follow; each node's own wins.
int32_t mq_set_mirrored(QObject* item, int32_t on) {
  QQmlContext* context = qmlContext(item);
  QQmlProperty enabled(item, QStringLiteral("LayoutMirroring.enabled"),
                       context);
  if (!context || !enabled.isValid()) return 0;
  enabled.write(on != 0);
  QQmlProperty(item, QStringLiteral("LayoutMirroring.childrenInherit"), context)
      .write(on != 0);
  return 1;
}

int32_t mq_mirrored(QObject* item) {
  auto* quick = qobject_cast<QQuickItem*>(item);
  if (!quick) return 0;
  return QQmlProperty(item, QStringLiteral("LayoutMirroring.enabled"),
                      qmlContext(item))
      .read()
      .toBool();
}
}

// ------------------------------------------------------------ GPU surfaces

static bool on_wayland() {
  return QGuiApplication::platformName().startsWith(QLatin1String("wayland"));
}

int32_t mq_platform_has_surfaces(void) {
  return on_wayland() ||
         QGuiApplication::platformName() == QLatin1String("xcb");
}

void* mq_wayland_display(void) {
  if (!on_wayland()) return nullptr;
  return QGuiApplication::platformNativeInterface()
      ->nativeResourceForIntegration("wl_display");
}

void* mq_window_wl_surface(QObject* window) {
  auto* w = qobject_cast<QWindow*>(window);
  if (!w || !w->handle() || !on_wayland()) return nullptr;
  return QGuiApplication::platformNativeInterface()->nativeResourceForWindow(
      "surface", w);
}

QObject* mq_item_window(QObject* item) {
  auto* quick = qobject_cast<QQuickItem*>(item);
  return quick ? quick->window() : nullptr;
}

double mq_window_dpr(QObject* window) {
  auto* w = qobject_cast<QWindow*>(window);
  return w ? w->devicePixelRatio() : 1.0;
}

// Qt's own decorations (without the compositor's) are part of the window's
// surface, around its content.
void mq_window_margins(QObject* window, int32_t* left, int32_t* top) {
  auto* w = qobject_cast<QWindow*>(window);
  QMargins m = w ? w->frameMargins() : QMargins();
  *left = m.left();
  *top = m.top();
}

// ----------------------------------------------------- GPU surface input

extern "C" {
void mq_set_input_callback(mq_input_callback callback) { g_input = callback; }

QObject* mq_surface_input_new(QObject* parent, uint64_t key) {
  return new SurfaceInputItem(qobject_cast<QQuickItem*>(parent), key);
}

void mq_surface_input_configure(QObject* item, int32_t takes, int32_t grabbed,
                                int32_t locked) {
  static_cast<SurfaceInputItem*>(item)->configure(takes, grabbed, locked);
}

// Kind 0: the platform's cursor; 1: none; 2: the pixels (straight RGBA8,
// copied), at `scale` pixels to a point, with the hotspot in points, as
// Qt takes it for a pixmap with a device pixel ratio; 3: Qt's own cursor
// whose Qt::CursorShape is `width`.
void mq_surface_input_cursor(QObject* item, int32_t kind, const uint8_t* rgba,
                             int32_t width, int32_t height, double scale,
                             int32_t hot_x, int32_t hot_y) {
  auto* input = static_cast<SurfaceInputItem*>(item);
  if (kind == 0) return input->setChosenCursor(std::nullopt);
  if (kind == 1) return input->setChosenCursor(QCursor(Qt::BlankCursor));
  if (kind == 3) return input->setChosenCursor(QCursor(Qt::CursorShape(width)));
  QImage image(rgba, width, height, width * 4, QImage::Format_RGBA8888);
  QPixmap pixmap = QPixmap::fromImage(image.copy());
  pixmap.setDevicePixelRatio(scale);
  input->setChosenCursor(QCursor(pixmap, hot_x, hot_y));
}

int32_t mq_window_states(QObject* window) {
  auto* w = qobject_cast<QWindow*>(window);
  return w ? int32_t(w->windowStates().toInt()) : 0;
}

void mq_window_set_states(QObject* window, int32_t states) {
  if (auto* w = qobject_cast<QWindow*>(window))
    w->setWindowStates(Qt::WindowStates(states));
}

int32_t mq_window_available_size(QObject* window, double* width,
                                 double* height) {
  auto* w = qobject_cast<QWindow*>(window);
  QScreen* screen =
      w && w->screen() ? w->screen() : QGuiApplication::primaryScreen();
  if (!screen) return 0;
  QSize available = screen->availableGeometry().size();
  QMargins frame = w ? w->frameMargins() : QMargins();
  *width = available.width() - frame.left() - frame.right();
  *height = available.height() - frame.top() - frame.bottom();
  return 1;
}

// The available geometry (less panels) of the screen at (x, y), else of
// the window's screen, else of the primary one: where a window placed at
// (x, y) goes, kept on a screen that's still there.
int32_t mq_screen_available_at(QObject* window, int32_t x, int32_t y,
                               int32_t* left, int32_t* top, int32_t* width,
                               int32_t* height) {
  auto* w = qobject_cast<QWindow*>(window);
  QScreen* screen = QGuiApplication::screenAt(QPoint(x, y));
  if (!screen)
    screen = w && w->screen() ? w->screen() : QGuiApplication::primaryScreen();
  if (!screen) return 0;
  QRect available = screen->availableGeometry();
  *left = available.x();
  *top = available.y();
  *width = available.width();
  *height = available.height();
  return 1;
}

// A real key press and release with a native scan code, through the
// window's shortcuts first, as the platform delivers it.
void mq_surface_key(QObject* window, int32_t key, uint32_t scan_code,
                    const char* text) {
  auto* quick = qobject_cast<QQuickWindow*>(window);
  QString t = QString::fromUtf8(text);
  if (qt_sendShortcutOverrideEvent(quick, 0, key, Qt::NoModifier, t, false, 1))
    return;
  QKeyEvent press(QEvent::KeyPress, key, Qt::NoModifier, scan_code, 0, 0, t);
  QKeyEvent release(QEvent::KeyRelease, key, Qt::NoModifier, scan_code, 0, 0,
                    t);
  QSpontaneKeyEvent::setSpontaneous(&press);
  QSpontaneKeyEvent::setSpontaneous(&release);
  // As QTest sends them: `sendEvent` would make them not the platform's.
  qApp->notify(quick, &press);
  qApp->notify(quick, &release);
}

void mq_surface_input_text(QObject* item, int32_t on) {
  static_cast<SurfaceInputItem*>(item)->setTextInput(on);
}
void mq_surface_input_method(QObject* item, int32_t on) {
  static_cast<SurfaceInputItem*>(item)->setInputMethod(on);
}

void mq_surface_input_caret(QObject* item, int32_t has, double x, double y,
                            double width, double height) {
  auto* input = static_cast<SurfaceInputItem*>(item);
  input->setCaret(has ? std::optional<QRectF>(QRectF(x, y, width, height))
                      : std::nullopt);
}

// Sent to the item as Qt's input method context sends a commit.
void mq_surface_commit(QObject* item, const char* text) {
  QInputMethodEvent event;
  event.setCommitString(QString::fromUtf8(text));
  QCoreApplication::sendEvent(item, &event);
}

// Sent to the item as Qt's input method context sends a composition, its
// caret shown at its end.
void mq_surface_compose(QObject* item, const char* text) {
  QString preedit = QString::fromUtf8(text);
  QList<QInputMethodEvent::Attribute> attributes;
  attributes.append(QInputMethodEvent::Attribute(
      QInputMethodEvent::Cursor, int(preedit.size()), 1, QVariant()));
  QInputMethodEvent event(preedit, attributes);
  QCoreApplication::sendEvent(item, &event);
}

uint64_t mq_window_xid(QObject* window) {
  auto* w = qobject_cast<QWindow*>(window);
  if (!w || !w->handle() ||
      QGuiApplication::platformName() != QLatin1String("xcb"))
    return 0;
  return w->winId();
}

int32_t mq_window_keyboard_grab(QObject* window, int32_t on) {
  auto* w = qobject_cast<QWindow*>(window);
  return w && w->setKeyboardGrabEnabled(on);
}

int32_t mq_window_active(QObject* window) {
  auto* w = qobject_cast<QWindow*>(window);
  return w && w->isActive();
}

// ------------------------------------------------------------- row models

QObject* mq_rows_new(QObject* parent, int32_t columns) {
  return new RowModel(parent, columns);
}

void mq_rows_insert(QObject* model, int32_t at, const uint64_t* keys,
                    int32_t count) {
  static_cast<RowModel*>(model)->insert(at, keys, count);
}

void mq_rows_remove(QObject* model, int32_t at, int32_t count) {
  static_cast<RowModel*>(model)->remove(at, count);
}

void mq_rows_move(QObject* model, int32_t from, int32_t count, int32_t to) {
  static_cast<RowModel*>(model)->move(from, count, to);
}

void mq_rows_reset(QObject* model, const uint64_t* keys, int32_t count) {
  static_cast<RowModel*>(model)->reset(keys, count);
}

void mq_rows_set_columns(QObject* model, int32_t count) {
  static_cast<RowModel*>(model)->setColumns(count);
}

// -------------------------------------------------------------- tree models

QObject* mq_tree_new(QObject* parent) { return new TreeModel(parent); }

void mq_tree_insert(QObject* model, uint64_t parent, int32_t at,
                    const uint64_t* keys, const uint8_t* expandable,
                    int32_t count) {
  static_cast<TreeModel*>(model)->insert(parent, at, keys, expandable, count);
}

void mq_tree_remove(QObject* model, uint64_t parent, int32_t at,
                    int32_t count) {
  static_cast<TreeModel*>(model)->remove(parent, at, count);
}

void mq_tree_move(QObject* model, uint64_t parent, int32_t from, int32_t count,
                  int32_t to) {
  static_cast<TreeModel*>(model)->move(parent, from, count, to);
}
}

// ------------------------------------------------------------ notifications

// What Plasma's own notifications are under KNotification: the
// freedesktop.org server on the session bus.
static const QString kNotifyService =
    QStringLiteral("org.freedesktop.Notifications");
static const QString kNotifyPath =
    QStringLiteral("/org/freedesktop/Notifications");

static mq_notify_callback g_notify = nullptr;

static void notify_call(uint64_t key, int32_t kind, uint32_t id = 0,
                        uint32_t reason = 0, const QString& text = {}) {
  if (!g_notify || g_exiting) return;
  QByteArray bytes = text.toUtf8();
  g_notify(key, kind, id, reason, bytes.constData());
}

void NotificationWatcher::actionInvoked(uint id, const QString& action) {
  notify_call(key, MQ_NOTIFICATION_ACTION, id, 0, action);
}

void NotificationWatcher::activationToken(uint id, const QString& token) {
  notify_call(key, MQ_NOTIFICATION_TOKEN, id, 0, token);
}

void NotificationWatcher::closed(uint id, uint reason) {
  notify_call(key, MQ_NOTIFICATION_CLOSED, id, reason);
}

void mq_set_notify_callback(mq_notify_callback callback) {
  g_notify = callback;
}

int32_t mq_watch_notifications(uint64_t key) {
  QDBusConnection bus = QDBusConnection::sessionBus();
  if (!bus.isConnected()) return 0;
  // By the service's name: Qt follows whoever owns it, and a server that
  // starts later (D-Bus activates it for the first notification).
  auto* watcher = new NotificationWatcher(key);
  watcher->setParent(qApp);
  bus.connect(kNotifyService, kNotifyPath, kNotifyService,
              QStringLiteral("ActionInvoked"), watcher,
              SLOT(actionInvoked(uint, QString)));
  bus.connect(kNotifyService, kNotifyPath, kNotifyService,
              QStringLiteral("ActivationToken"), watcher,
              SLOT(activationToken(uint, QString)));
  bus.connect(kNotifyService, kNotifyPath, kNotifyService,
              QStringLiteral("NotificationClosed"), watcher,
              SLOT(closed(uint, uint)));
  return 1;
}

// What the server can do (`actions`, `body-markup`), asked once, before
// the first notification, as KNotification does; those sent meanwhile wait.
static std::optional<QStringList> g_notify_capabilities;
static QList<std::function<void()>> g_notify_waiting;

static void with_capabilities(QDBusConnection bus, std::function<void()> then) {
  if (g_notify_capabilities) return then();
  g_notify_waiting.append(std::move(then));
  if (g_notify_waiting.size() > 1) return;
  auto message = QDBusMessage::createMethodCall(
      kNotifyService, kNotifyPath, kNotifyService,
      QStringLiteral("GetCapabilities"));
  auto* watcher = new QDBusPendingCallWatcher(bus.asyncCall(message), qApp);
  QObject::connect(watcher, &QDBusPendingCallWatcher::finished, qApp,
                   [](QDBusPendingCallWatcher* call) {
                     QDBusPendingReply<QStringList> reply = *call;
                     call->deleteLater();
                     // Without an answer, none: the notification then says
                     // what's wrong.
                     g_notify_capabilities =
                         reply.isError() ? QStringList() : reply.value();
                     const auto waiting = std::exchange(g_notify_waiting, {});
                     for (const auto& then : waiting) then();
                   });
}

// Nothing on the bus to show it: no server, or one D-Bus couldn't start.
static bool no_server(const QDBusError& error) {
  switch (error.type()) {
    case QDBusError::ServiceUnknown:
    case QDBusError::NoServer:
    case QDBusError::Disconnected:
      return true;
    default:
      return error.name() ==
                 QLatin1String("org.freedesktop.DBus.Error.NameHasNoOwner") ||
             error.name().startsWith(
                 QLatin1String("org.freedesktop.DBus.Error.Spawn."));
  }
}

void mq_notify(uint64_t key, uint32_t replaces, const char* title,
               const char* body) {
  QDBusConnection bus = QDBusConnection::sessionBus();
  if (!bus.isConnected()) return notify_call(key, MQ_NOTIFY_UNAVAILABLE);
  const QString summary = QString::fromUtf8(title),
                text = body ? QString::fromUtf8(body) : QString();
  with_capabilities(bus, [bus, key, replaces, summary, text]() {
    const QStringList& capabilities = *g_notify_capabilities;
    // The app's name and icon, and its desktop file, by which Plasma
    // groups its notifications and lists the app in its settings.
    QString name = QGuiApplication::applicationDisplayName();
    if (name.isEmpty()) name = QGuiApplication::applicationName();
    QVariantMap hints;
    if (const QString id = QGuiApplication::desktopFileName(); !id.isEmpty())
      hints.insert(QStringLiteral("desktop-entry"), id);
    // The click is the default action, which servers show as no button.
    QStringList actions;
    if (capabilities.contains(QLatin1String("actions")))
      actions << QStringLiteral("default") << QString();
    // The app's text is plain: where the server reads markup, `<` is text.
    const bool markup = capabilities.contains(QLatin1String("body-markup"));
    auto message = QDBusMessage::createMethodCall(
        kNotifyService, kNotifyPath, kNotifyService, QStringLiteral("Notify"));
    message << name << uint(replaces) << QGuiApplication::windowIcon().name()
            << summary << (markup ? text.toHtmlEscaped() : text) << actions
            << hints << int32_t(-1);
    auto* watcher = new QDBusPendingCallWatcher(bus.asyncCall(message), qApp);
    QObject::connect(
        watcher, &QDBusPendingCallWatcher::finished, qApp,
        [key](QDBusPendingCallWatcher* call) {
          QDBusPendingReply<uint> reply = *call;
          call->deleteLater();
          if (!reply.isError())
            return notify_call(key, MQ_NOTIFY_SHOWN, reply.value());
          if (no_server(reply.error()))
            return notify_call(key, MQ_NOTIFY_UNAVAILABLE);
          notify_call(key, MQ_NOTIFY_FAILED, 0, 0, reply.error().message());
        });
  });
}

void mq_close_notification(uint32_t id) {
  QDBusConnection bus = QDBusConnection::sessionBus();
  auto message = QDBusMessage::createMethodCall(
      kNotifyService, kNotifyPath, kNotifyService,
      QStringLiteral("CloseNotification"));
  message << uint(id);
  bus.send(message);
}

// As KDE apps answer a click on their notification (KWindowSystem): the
// server's token goes where Qt's Wayland plugin takes it from as a window
// asks to be active, and the window the user last used comes up. With no
// window open, the app's next one takes it as it shows. X11 has no token:
// the window asks, and KWin's focus stealing prevention decides.
void mq_raise_app(const char* token) {
  if (token && on_wayland()) qputenv("XDG_ACTIVATION_TOKEN", token);
  QWindow* window = g_last_focus;
  if (!window || !window->isVisible()) {
    window = nullptr;
    for (QWindow* candidate : QGuiApplication::topLevelWindows())
      if (candidate->isVisible() && qobject_cast<QQuickWindow*>(candidate)) {
        window = candidate;
        break;
      }
  }
  if (!window) return;
  window->raise();
  window->requestActivate();
}

// A tray click's token, as KStatusNotifierItem's ProvideXdgActivationToken
// keeps it (KWindowSystem::setCurrentXdgActivationToken): the item's window
// takes it when it asks to be active, or when it first shows.
void mq_set_activation_token(const char* token) {
  if (token && on_wayland()) qputenv("XDG_ACTIVATION_TOKEN", token);
}

// ------------------------------------------------------------ single instance

static mq_reopen_callback g_reopen = nullptr;

void mq_set_reopen_callback(mq_reopen_callback callback) {
  g_reopen = callback;
}

// Where GIO exports an application: its id with '.' as '/' and '-' as '_'.
static QString application_path(QString id) {
  return QLatin1Char('/') + id.replace(QLatin1Char('.'), QLatin1Char('/'))
                                .replace(QLatin1Char('-'), QLatin1Char('_'));
}

// The platform data keys GTK's backend sends a launch's arguments (as) and
// folder (s) in, next to the activation token, as text for a running
// instance of a version before the bytes.
static const QString kArgs = QStringLiteral("mitsuami-args");
static const QString kCwd = QStringLiteral("mitsuami-cwd");
// The same as they are (aay, ay): D-Bus strings are UTF-8, and a file's
// name in an argument needn't be. Read first where they came.
static const QString kArgv = QStringLiteral("mitsuami-argv");
static const QString kCwdBytes = QStringLiteral("mitsuami-cwd-bytes");

// QtDBus sends and reads a list of byte arrays (aay) once it knows it.
static void register_byte_lists() {
  static const bool registered = [] {
    qDBusRegisterMetaType<QList<QByteArray>>();
    return true;
  }();
  (void)registered;
}

// A later launch: the last window comes forward with its token (or the
// next one to show takes it), then the app hears.
static void reopened(const QList<QByteArray>& files, const QVariantMap& data) {
  QString token = data.value(QStringLiteral("activation-token")).toString();
  if (token.isEmpty())
    token = data.value(QStringLiteral("desktop-startup-id")).toString();
  const QByteArray token_bytes = token.toUtf8();
  mq_raise_app(token.isEmpty() ? nullptr : token_bytes.constData());
  if (!g_reopen || g_exiting) return;
  // The bytes where they came, else the text an older launch sent.
  register_byte_lists();
  QList<QByteArray> arg_bytes;
  if (data.contains(kArgv)) {
    arg_bytes = qdbus_cast<QList<QByteArray>>(data.value(kArgv));
  } else {
    for (const QString& arg : qdbus_cast<QStringList>(data.value(kArgs)))
      arg_bytes.append(arg.toUtf8());
  }
  const QByteArray cwd_bytes =
      data.contains(kCwdBytes) ? qdbus_cast<QByteArray>(data.value(kCwdBytes))
                               : data.value(kCwd).toString().toUtf8();
  std::vector<const char*> arg_ptrs, file_ptrs;
  for (const QByteArray& b : arg_bytes) arg_ptrs.push_back(b.constData());
  for (const QByteArray& b : files) file_ptrs.push_back(b.constData());
  g_reopen(arg_ptrs.data(), int32_t(arg_ptrs.size()),
           cwd_bytes.isEmpty() ? nullptr : cwd_bytes.constData(),
           file_ptrs.data(), int32_t(file_ptrs.size()));
}

void ApplicationAdaptor::Activate(const QVariantMap& platform_data) {
  reopened({}, platform_data);
}

void ApplicationAdaptor::Open(const QStringList& uris,
                              const QVariantMap& platform_data) {
  // A file's bytes from its URL's escapes, not decoded as text: its name
  // needn't be UTF-8.
  QList<QByteArray> files;
  for (const QString& uri : uris) {
    const QUrl url(uri);
    if (url.isLocalFile())
      files.append(QByteArray::fromPercentEncoding(
          url.path(QUrl::FullyEncoded).toLatin1()));
  }
  reopened(files, platform_data);
}

// mitsuami apps export no actions: it brings the app forward, as Activate.
void ApplicationAdaptor::ActivateAction(const QString&, const QVariantList&,
                                        const QVariantMap& platform_data) {
  reopened({}, platform_data);
}

int32_t mq_claim_instance(const char* id_utf8, const char* token,
                          const char* startup_id, const char* const* args,
                          int32_t nargs, const char* cwd, char** error) {
  QDBusConnection bus = QDBusConnection::sessionBus();
  if (!bus.isConnected()) {
    *error = dup(bus.lastError().message());
    return MQ_INSTANCE_UNCLAIMED;
  }
  const QString id = QString::fromUtf8(id_utf8);
  const QString path = application_path(id);
  QVariantMap data;
  if (token)
    data.insert(QStringLiteral("activation-token"), QString::fromUtf8(token));
  // As GTK sends it: a GTK primary on X11 brings its window up with it.
  if (startup_id)
    data.insert(QStringLiteral("desktop-startup-id"),
                QString::fromUtf8(startup_id));
  // As they are, and as text (lossy) for an instance that reads only that.
  register_byte_lists();
  QList<QByteArray> argv;
  QStringList list;
  for (int32_t i = 0; i < nargs; ++i) {
    argv.append(QByteArray(args[i]));
    list.append(QString::fromUtf8(args[i]));
  }
  data.insert(kArgv, QVariant::fromValue(argv));
  data.insert(kArgs, list);
  if (cwd) {
    data.insert(kCwdBytes, QByteArray(cwd));
    data.insert(kCwd, QString::fromUtf8(cwd));
  }
  // Twice: a running one that's ending (its loop quit, its process not
  // yet gone) doesn't answer, and the id is free once it has ended.
  for (int attempt = 0; attempt < 2; ++attempt) {
    // The object first, so a launch that finds the name finds it too.
    auto* adaptor = new ApplicationAdaptor(qApp);
    bus.registerObject(path, adaptor, QDBusConnection::ExportAllSlots);
    if (bus.registerService(id)) return MQ_INSTANCE_PRIMARY;
    bus.unregisterObject(path);
    delete adaptor;
    if (!bus.interface()->isServiceRegistered(id)) {
      *error = dup(bus.lastError().message());
      return MQ_INSTANCE_UNCLAIMED;
    }
    auto message = QDBusMessage::createMethodCall(
        id, path, QStringLiteral("org.freedesktop.Application"),
        QStringLiteral("Activate"));
    message << data;
    // Long enough for a busy app's loop to come round.
    const QDBusMessage reply = bus.call(message, QDBus::Block, 10000);
    if (reply.type() != QDBusMessage::ErrorMessage)
      return MQ_INSTANCE_HANDED_OVER;
    if (attempt == 1 || bus.interface()->isServiceRegistered(id)) {
      *error = dup(reply.errorMessage());
      return MQ_INSTANCE_FAILED;
    }
  }
  return MQ_INSTANCE_FAILED;
}

int32_t mq_loop_runs_glib(void) {
  QAbstractEventDispatcher* dispatcher = QAbstractEventDispatcher::instance();
  return dispatcher && dispatcher->inherits("QEventDispatcherGlib");
}
