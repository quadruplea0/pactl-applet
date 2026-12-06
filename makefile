PREFIX ?= $(HOME)/.local
BINDIR ?= $(PREFIX)/bin
APPLICATIONSDIR ?= $(PREFIX)/share/applications

.PHONY: build install uninstall

build:
	cargo build --release

install: build
	install -Dm755 target/release/cosmic-applet-monochrome-mediacontrol $(BINDIR)/volctl
	install -Dm644 data/dev.quadruplea.volctl.desktop \
		$(APPLICATIONSDIR)/dev.quadruplea.volctl.desktop

uninstall:
	rm -f $(BINDIR)/volctl
	rm -f $(APPLICATIONSDIR)/dev.quadruplea.volctl.desktop
