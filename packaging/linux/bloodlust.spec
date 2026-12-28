# Packs files that are already built. `cargo xtask package` defines version and tree.
Name: bloodlust
Version: %{version}
Release: 1
Summary: Download manager with a taste for speed
License: GPL-3.0-only
URL: https://github.com/yappologistic/BloodLust

# Loaded when the app starts, so rpm cannot find them in the program by itself. Sonames, since
# the distributions name the packages differently.
Requires: libxkbcommon.so.0()(64bit)
Requires: libwayland-client.so.0()(64bit)
# Without them no server can prove who it is.
Requires: ca-certificates
Recommends: libxkbcommon-x11.so.0()(64bit)
Recommends: libvulkan.so.1()(64bit)
Recommends: xdg-utils
Recommends: xdg-desktop-portal

%global debug_package %{nil}
%global __strip /bin/true
%global _build_id_links none
# The times in the package are those of the commit, and nothing names the computer that packed it.
%global use_source_date_epoch_as_buildtime 1
%global clamp_mtime_to_source_date_epoch 1
%global _buildhost localhost

%description
Splits downloads into many connections, goes on where it stopped, keeps queues with a schedule and
takes downloads over from the browser.

%install
cp -a %{tree}/. %{buildroot}

%files
/usr/bin/bloodlust
/usr/lib/bloodlust
/usr/share/applications/io.github.yappologistic.BloodLust.desktop
/usr/share/doc/bloodlust
/usr/share/icons/hicolor/*/apps/*
/usr/share/metainfo/io.github.yappologistic.BloodLust.metainfo.xml
