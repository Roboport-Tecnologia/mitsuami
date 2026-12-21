// Whether Kirigami can run here, asked before Qt starts: with `gtk-kde`
// the app runs on GTK when it can't. Apart from shim.cpp, so asking needs
// no QApplication.

#include <QDir>
#include <QFileInfo>
#include <QLibraryInfo>
#include <QSettings>
#include <cstdlib>
#include <cstring>

#include "shim.h"

extern "C" {

// Kirigami's QML modules and KDE's Quick Controls style aren't libraries
// the shim links: the QML engine finds them as it imports them. So they're
// looked for where it looks (QQmlEngine::importPathList's folders: the two
// variables, the program's folder, qt.conf's, Qt's own), without starting
// Qt, which would connect to the display and set the style before the app
// knows it runs on Kirigami.
int32_t mq_probe(char** missing) {
  QStringList folders;
  for (const char* name : {"QML_IMPORT_PATH", "QML2_IMPORT_PATH"}) {
    folders += qEnvironmentVariable(name).split(QDir::listSeparator(),
                                                Qt::SkipEmptyParts);
  }
  // QCoreApplication::applicationDirPath needs the application.
  const QString program = QFileInfo(QStringLiteral("/proc/self/exe"))
                              .canonicalFilePath()
                              .section(QLatin1Char('/'), 0, -2);
  folders += program;
  // Qt reads the qt.conf beside the program only once the application
  // exists, so here it's read as Qt would (its documented defaults): an
  // AppImage's points at the QML it bundles.
  const QString conf = program + QStringLiteral("/qt.conf");
  if (QFileInfo::exists(conf)) {
    QSettings settings(conf, QSettings::IniFormat);
    settings.beginGroup(QStringLiteral("Paths"));
    const QString prefix = QDir(program).absoluteFilePath(
        settings.value(QStringLiteral("Prefix"), QStringLiteral("."))
            .toString());
    const QString qml = settings
                            .value(QStringLiteral("QmlImports"),
                                   settings.value(QStringLiteral("Qml2Imports"),
                                                  QStringLiteral("qml")))
                            .toString();
    folders += QDir::cleanPath(QDir(prefix).absoluteFilePath(qml));
  }
  folders += QLibraryInfo::path(QLibraryInfo::QmlImportsPath);
  struct Needed {
    const char* module;
    const char* package;
  };
  const Needed needed[] = {
      {"org.kde.kirigami", "Kirigami"},
      {"org.kde.kirigami.delegates", "Kirigami"},
      {"org.kde.desktop", "qqc2-desktop-style"},
  };
  for (const Needed& n : needed) {
    const QString path = QString::fromLatin1(n.module).replace(
        QLatin1Char('.'), QLatin1Char('/'));
    bool found = false;
    for (const QString& folder : folders) {
      if (QFileInfo::exists(folder + QLatin1Char('/') + path +
                            QStringLiteral("/qmldir"))) {
        found = true;
        break;
      }
    }
    if (!found) {
      const QByteArray why =
          QStringLiteral("the QML module %1 (%2) isn't in %3")
              .arg(QLatin1String(n.module), QLatin1String(n.package),
                   folders.join(QStringLiteral(", ")))
              .toUtf8();
      *missing = static_cast<char*>(malloc(why.size() + 1));
      memcpy(*missing, why.constData(), why.size() + 1);
      return 0;
    }
  }
  return 1;
}
}
