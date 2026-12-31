# The packages of Fedora, of what lay.sh laid: the same programs as Debian's. rpmbuild -bb --define 'laid <folder>'
# --define 'made <version, ~ before test or beta>'. No scripts, for the reasons in deb.sh.
%global debug_package %{nil}
%global __os_install_post %{nil}
# built where it is not compiled
%global _build_id_links none

Name:           youmo-ime
Version:        %{made}
Release:        1
Summary:        Youmo input method: the engine and the settings
License:        LGPL-2.1-or-later
URL:            https://github.com/Sraw/youmo-ime

%description
幽默输入法的引擎和设置程序：拼音、双拼、五笔等码表和英文，完全离线。
To type with it, install youmo-ime-fcitx5 or youmo-ime-ibus as well.

%package -n youmo-ime-fcitx5
Summary:        Youmo input method for fcitx5
Requires:       youmo-ime%{?_isa} = %{version}-%{release}
Requires:       fcitx5%{?_isa} >= 5.0.21

%description -n youmo-ime-fcitx5
幽默输入法接到 fcitx5 上的部分。

%package -n youmo-ime-ibus
Summary:        Youmo input method for IBus
Requires:       youmo-ime%{?_isa} = %{version}-%{release}
Requires:       ibus%{?_isa} >= 1.5.27

%description -n youmo-ime-ibus
幽默输入法接到 IBus 上的部分。

%install
cp -a %{laid}/youmo-ime/. %{laid}/youmo-ime-fcitx5/. %{laid}/youmo-ime-ibus/. %{buildroot}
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
%dir %{_licensedir}/youmo-ime
%license %{_licensedir}/youmo-ime/copyright

%files -n youmo-ime-fcitx5
# what it needs is looked for in programs alone
%attr(0755,root,root) %{_libdir}/fcitx5/youmo.so
%{_datadir}/fcitx5/addon/youmo.conf
%{_datadir}/fcitx5/inputmethod/youmo.conf
%{_datadir}/icons/hicolor/scalable/apps/youmo-*.svg
%dir %{_licensedir}/youmo-ime-fcitx5
%license %{_licensedir}/youmo-ime-fcitx5/copyright

%files -n youmo-ime-ibus
%{_libexecdir}/youmo/ibus-engine-youmo
%{_datadir}/ibus/component/youmo.xml
%dir %{_licensedir}/youmo-ime-ibus
%license %{_licensedir}/youmo-ime-ibus/copyright
