# RPM spec skeleton for BCF (template — see PACKAGING.md).
# Replace REPLACE_ME_VERSION, then: rpmbuild -bb bcf.spec
Name:           bcf
Version:        REPLACE_ME_VERSION
Release:        1%{?dist}
Summary:        BCF — BIOS Creator and Fixer (firmware toolkit)
License:        MIT
URL:            https://github.com/mohaaw/bcf
Source0:        https://github.com/mohaaw/bcf/releases/download/v%{version}/bcf-%{version}-linux-x64
BuildArch:      x86_64
Requires:       libX11 libxcb wayland-libs mesa-libGL mesa-libEGL

%description
Free, open-source BIOS/UEFI firmware inspector, extractor, comparer and
repair toolkit. Reads files only; never touches hardware.

%prep
# binary release: nothing to unpack

%install
install -Dm755 %{SOURCE0} %{buildroot}%{_bindir}/bcf

%files
%{_bindir}/bcf

%changelog
* REPLACE_ME_DATE BCF Contributors - REPLACE_ME_VERSION-1
- Initial RPM skeleton.
