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
	install -Dm644 packaging/filefinder.FileManager1.service -t "$(DESTDIR)/usr/share/dbus-1/services"
	install -Dm755 tools/filefinder-mpris "$(DESTDIR)/usr/lib/filefinder/filefinder-mpris"
# The background self-update helper and the polkit action that lets the local session run it without a password.
	install -Dm755 tools/filefinder-update "$(DESTDIR)/usr/lib/filefinder/filefinder-update"
	install -Dm644 packaging/io.github.ahaan-shah.filefinder.update.policy -t "$(DESTDIR)/usr/share/polkit-1/actions"
	install -Dm644 packaging/filefinder.desktop -t "$(DESTDIR)/usr/share/applications"
	install -Dm644 packaging/filefinder.svg -t "$(DESTDIR)/usr/share/icons/hicolor/scalable/apps"
	install -Dm644 LICENSE THIRD-PARTY-LICENSES.txt -t "$(DESTDIR)/usr/share/licenses/filefinder"
# An alpm hook, not a scriptlet, prints the per-user undo commands on removal.
	install -Dm644 packaging/filefinder.hook -t "$(DESTDIR)/usr/share/libalpm/hooks"
# The Markdown figure engine's scripts (maths and Mermaid), which src/paths.rs figures_dir() finds.
	install -Dm644 figures/vendor/*.mjs -t "$(DESTDIR)/usr/share/filefinder/figures/vendor"
	install -Dm644 figures/vendor/LICENSES/* -t "$(DESTDIR)/usr/share/filefinder/figures/vendor/LICENSES"
	install -Dm644 figures/js/FigureWorker.mjs -t "$(DESTDIR)/usr/share/filefinder/figures/js"
# Only the catalogs, which src/i18n/mod.rs reads from /usr/share/filefinder/i18n; the rest of i18n/ is build and test data.
	for catalog in i18n/*/filefinder.json; do install -Dm644 "$$catalog" "$(DESTDIR)/usr/share/filefinder/$$catalog" || exit 1; done
