#!/bin/bash
set -euo pipefail
version=$1
mkdir -p former
cp "undertone-$version-installer.exe" "former/brown-noise-$version-installer.exe"
tar -xzf "undertone-$version-linux.tar.gz" -C former
mv "former/undertone-$version-linux" "former/brown-noise-$version-linux"
mv "former/brown-noise-$version-linux/undertone" "former/brown-noise-$version-linux/brown-noise"
tar -czf "former/brown-noise-$version-linux.tar.gz" -C former "brown-noise-$version-linux"
