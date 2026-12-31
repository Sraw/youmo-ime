# The packages of Fedora, of what lay.sh laid: the same programs as Debian's. rpmbuild -bb --define 'laid <folder>'
# --define 'made <version, ~ before test or beta>'. No scripts, for the reasons in deb.sh.
%global debug_package %{nil}
%global __os_install_post %{nil}
# built where it is not compiled
%global _build_id_links none

Name:           youmo
Version:        %{made}
Release:        1
Summary:        Youmo input method: the engine and the settings
License:        LGPL-2.1-or-later
URL:            https://github.com/Sraw/youmo-ime

%description
幽默输入法的引擎和设置程序：拼音、双拼、五笔等码表和英文，完全离线。
To type with it, install fcitx5-youmo or ibus-youmo as well.

%package -n fcitx5-youmo
Summary:        Youmo input method for fcitx5
Requires:       youmo%{?_isa} = %{version}-%{release}
Requires:       fcitx5%{?_isa} >= 5.0.21

%description -n fcitx5-youmo
幽默输入法接到 fcitx5 上的部分。

%package -n ibus-youmo
Summary:        Youmo input method for IBus
Requires:       youmo%{?_isa} = %{version}-%{release}
Requires:       ibus%{?_isa} >= 1.5.27

%description -n ibus-youmo
幽默输入法接到 IBus 上的部分。

%install
cp -a %{laid}/youmo/. %{laid}/fcitx5-youmo/. %{laid}/ibus-youmo/. %{buildroot}
mkdir -p %{buildroot}%{_libdir}/fcitx5
mv %{buildroot}/addon/youmo.so %{buildroot}%{_libdir}/fcitx5/
rmdir %{buildroot}/addon
# what is in the documents' folder is left out where a system is put in without them, as containers are
mkdir -p %{buildroot}%{_licensedir}
mv %{buildroot}%{_datadir}/doc/* %{buildroot}%{_licensedir}/
rmdir %{buildroot}%{_datadir}/doc
chmod -R u=rwX,go=rX %{buildroot}

%files
%{_bindir}/youmo-settings
%dir %{_libexecdir}/youmo
%{_libexecdir}/youmo/youmo-engine
%{_datadir}/youmo
%{_datadir}/applications/youmo-settings.desktop
%{_datadir}/dbus-1/services/io.github.sraw.youmo.Engine.service
%{_datadir}/icons/hicolor/*/apps/youmo.png
%{_prefix}/lib/systemd/user/youmo-engine.service
%dir %{_licensedir}/youmo
%license %{_licensedir}/youmo/copyright

%files -n fcitx5-youmo
# what it needs is looked for in programs alone
%attr(0755,root,root) %{_libdir}/fcitx5/youmo.so
%{_datadir}/fcitx5/addon/youmo.conf
%{_datadir}/fcitx5/inputmethod/youmo.conf
%{_datadir}/icons/hicolor/scalable/apps/youmo-*.svg
%dir %{_licensedir}/fcitx5-youmo
%license %{_licensedir}/fcitx5-youmo/copyright

%files -n ibus-youmo
%{_libexecdir}/youmo/ibus-engine-youmo
%{_datadir}/ibus/component/youmo.xml
%dir %{_licensedir}/ibus-youmo
%license %{_licensedir}/ibus-youmo/copyright
