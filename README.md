# Prebuilt binaries

Built from commit 691c7c982027005fee7cd1418e0f8b3f6e35e891 of the main branch by `tools/build-native.sh` (native-arm64.tar.zst) and
`tools/build-boot.sh` (boot-native-holo.img, installer.img). The installer downloads them and checks them against
`manifest.json`. This branch is replaced by each new build (`tools/publish-prebuilt.sh`).
