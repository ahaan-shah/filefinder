# PKGBUILD package() runs make DESTDIR="$pkgdir" VERSION="$pkgver-$pkgrel" install after build() fills target/.
ifeq ($(strip $(VERSION)),)
$(error VERSION is required: make DESTDIR=<root> VERSION=<pkgver>-<pkgrel> install)
endif

.PHONY: install
install:
	install -Dm755 target/release/filefinder "$(DESTDIR)/usr/bin/filefinder"
	install -Dm755 target/release/filefinder-gui "$(DESTDIR)/usr/bin/filefinder-gui"
	install -Dm755 tools/filefinder-gio-auth "$(DESTDIR)/usr/lib/filefinder/filefinder-gio-auth"
	install -Dm755 tools/filefinder-udisks "$(DESTDIR)/usr/lib/filefinder/filefinder-udisks"
# The portal backend, its registration and its D-Bus activation; xdg-desktop-portal reads portals/ out of every data dir.
	install -Dm755 tools/filefinder-portal "$(DESTDIR)/usr/lib/filefinder/filefinder-portal"
	install -Dm644 packaging/filefinder.portal -t "$(DESTDIR)/usr/share/xdg-desktop-portal/portals"
	install -Dm644 packaging/org.freedesktop.impl.portal.desktop.filefinder.service -t "$(DESTDIR)/usr/share/dbus-1/services"
# Vendor-named like dolphin's, thunar's and nemo's: nautilus owns the plain FileManager1 service path, so pacman would refuse it.
	install -Dm755 tools/filefinder-filemanager1 "$(DESTDIR)/usr/lib/filefinder/filefinder-filemanager1"
	install -Dm644 packaging/com.thisisgm.filefinder.FileManager1.service -t "$(DESTDIR)/usr/share/dbus-1/services"
	install -Dm755 tools/filefinder-mpris "$(DESTDIR)/usr/lib/filefinder/filefinder-mpris"
	install -Dm644 packaging/com.thisisgm.filefinder.desktop -t "$(DESTDIR)/usr/share/applications"
	install -Dm644 packaging/com.thisisgm.filefinder.svg -t "$(DESTDIR)/usr/share/icons/hicolor/scalable/apps"
	install -Dm644 LICENSE THIRD-PARTY-LICENSES.txt -t "$(DESTDIR)/usr/share/licenses/filefinder"
# Issue 173: an alpm hook, not a scriptlet, prints the per-user undo commands on removal.
	install -Dm644 packaging/filefinder.hook -t "$(DESTDIR)/usr/share/libalpm/hooks"
# paths.rs looks for /usr/share/filefinder/ui/boot/shell.qml, so the UI ships as data beside the binary.
	install -Dm644 ui/qmldir ui/*.qml ui/*.js -t "$(DESTDIR)/usr/share/filefinder/ui"
	install -Dm644 ui/js/*.js ui/js/*.mjs -t "$(DESTDIR)/usr/share/filefinder/ui/js"
	install -Dm644 ui/vendor/*.mjs -t "$(DESTDIR)/usr/share/filefinder/ui/vendor"
	install -Dm644 ui/vendor/LICENSES/* -t "$(DESTDIR)/usr/share/filefinder/ui/vendor/LICENSES"
# The shell, the picker and the two tab tear-off windows, in their own directory so ui/qmldir's singletons stay off the startup path.
	install -Dm644 ui/boot/shell.qml ui/boot/picker.qml ui/boot/filefindertab.qml ui/boot/tabtearoff.qml -t "$(DESTDIR)/usr/share/filefinder/ui/boot"
# The bar plugin, flat as src/shelfplugin.rs copies it into the user's plugin directory when the shelf is enabled.
	install -Dm644 shelf/manifest.json shelf/README.md shelf/*.qml shelf/*.js -t "$(DESTDIR)/usr/share/filefinder/shelf"
# Only the catalogs, which src/i18n/mod.rs reads from /usr/share/filefinder/i18n; the rest of i18n/ is build and test data.
	for catalog in i18n/*/filefinder.json; do install -Dm644 "$$catalog" "$(DESTDIR)/usr/share/filefinder/$$catalog" || exit 1; done
# The package's own version on the copy, so every build and rebuild replaces the user's (docs/release.md).
	sed -i "s/^  \"version\": \"[^\"]*\",\$$/  \"version\": \"$(VERSION)\",/" "$(DESTDIR)/usr/share/filefinder/shelf/manifest.json"
	grep -qF "  \"version\": \"$(VERSION)\"," "$(DESTDIR)/usr/share/filefinder/shelf/manifest.json" || { echo "filefinder: /usr/share/filefinder/shelf/manifest.json does not carry the version $(VERSION)" >&2; exit 1; }
