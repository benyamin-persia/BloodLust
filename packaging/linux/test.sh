#!/bin/sh
# Installs the packages for this machine's processor in containers, on the oldest systems the README
# names and on a new one, starts each, and removes it again.
# The commands in single quotes are for the shell in the container, which knows cpu and deb.
# shellcheck disable=SC2016
set -eu

dir=$(cd "$1" && pwd)
cpu=$(uname -m)
case "$cpu" in
  x86_64) deb=amd64 ;;
  aarch64) deb=arm64 ;;
  *) echo "there are no packages for $cpu" >&2 && exit 1 ;;
esac

on() {
  image=$1 && shift
  docker run --rm -v "$dir:/packages:ro" -e "cpu=$cpu" -e "deb=$deb" "$image" sh -euc "$1"
}

gone='test ! -e /usr/lib/bloodlust && test ! -e /usr/bin/bloodlust'

echo "== deb, on Ubuntu 22.04"
on ubuntu:22.04 '
  apt-get -q update > /dev/null
  DEBIAN_FRONTEND=noninteractive apt-get install --yes --no-install-recommends \
    /packages/*_"$deb".deb > /dev/null
  bloodlust --self-test
  dpkg --remove bloodlust
  '"$gone"

for fedora in 36 43; do
  echo "== rpm, on Fedora $fedora"
  on "fedora:$fedora" '
    dnf --quiet --assumeyes install /packages/*."$cpu".rpm
    bloodlust --self-test
    dnf --quiet --assumeyes remove bloodlust
    '"$gone"
done

echo "== rpm, on openSUSE Leap 15.6"
on opensuse/leap:15.6 '
  zypper --quiet --non-interactive install --no-recommends --allow-unsigned-rpm \
    /packages/*."$cpu".rpm
  bloodlust --self-test
  zypper --quiet --non-interactive remove bloodlust
  '"$gone"

echo "== archive, on Debian 12"
on debian:12-slim '
  tar -xzf /packages/*_linux-"$cpu".tar.gz -C /tmp
  /tmp/BloodLust/bloodlust --self-test'

if [ "$cpu" = x86_64 ]; then
  echo "== AppImage, on Debian 12"
  on debian:12-slim '
    cp /packages/*.AppImage /tmp/bloodlust && chmod +x /tmp/bloodlust
    # A container has no FUSE, so this one unpacks itself first.
    /tmp/bloodlust --appimage-extract-and-run --self-test'
fi
