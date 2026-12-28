# Third-party notices

BloodLust is under the [GNU General Public License, version 3](LICENSE). Its packages also hold the
work of others. This page names it and passes on the licences.

## Fonts

All are under the [SIL Open Font License, version 1.1](https://openfontlicense.org). The texts are below.

- [Alegreya](https://github.com/huertatipografica/Alegreya), Copyright 2011 The Alegreya Project Authors
- [Alegreya Sans](https://github.com/huertatipografica/Alegreya-Sans), Copyright 2013 The Alegreya Sans
  Project Authors
- [Grenze Gotisch](https://github.com/Omnibus-Type/Grenze-Gotisch), Copyright 2020 The Grenze Gotisch
  Project Authors

## Pictures and code inside Rune

- Mouse pointers from Chromium, Copyright 2015 The Chromium Authors, under a BSD licence with
  three clauses. The text is below.
- Bindings for Windows from [windows-rs](https://github.com/microsoft/windows-rs), Copyright (c)
  Microsoft Corporation, under the MIT licence.

## The core

`bloodlust-core` is compiled by [Blood](https://github.com/anomalyco/blood), Copyright (c) 2026 Anomaly,
and holds parts of its standard library, under the MIT licence. Those parts follow, among others:

- [Unicode](https://www.unicode.org/license.txt) character data, Copyright 1991 to 2026 Unicode,
  Inc., under the Unicode License V3. The text is below.
- [Żmij](https://github.com/vitaut/zmij), Copyright (c) 2025 Victor Zverovich, under the MIT licence
- [Dragonbox](https://github.com/jk-jeon/dragonbox), Copyright 2020 to 2025 Junekey Jeon, under the
  Apache License 2.0 with LLVM Exceptions

## The Windows packages

`vcruntime140.dll` is the Microsoft Visual C++ runtime, Copyright (c) Microsoft Corporation. It is
passed on unchanged under the
[terms for redistributable code](https://learn.microsoft.com/visualstudio/releases/2022/redistribution)
of Visual Studio.

## The AppImage

The AppImage starts with the
[type 2 runtime](https://github.com/AppImage/type2-runtime), Copyright (c) 2004 to 2024 Simon Peter
and contributors, under the MIT licence. It holds
[libfuse](https://github.com/libfuse/libfuse) under the LGPL 2.1,
[squashfuse](https://github.com/vasi/squashfuse) under a BSD licence with two clauses,
[Zstandard](https://github.com/facebook/zstd) under a BSD licence,
[musl](https://musl.libc.org) under the MIT licence and
[mimalloc](https://github.com/microsoft/mimalloc) under the MIT licence. Their sources are at those
addresses; `packaging/linux/appimage-runtime.sh` says which build this is.
