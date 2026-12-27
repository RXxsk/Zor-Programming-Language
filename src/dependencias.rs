//! Inventario de dependencias de `zorc` para el SBOM (0.9.0).
//!
//! Generado desde `Cargo.lock` y los metadatos de crates.io al
//! introducir las dependencias revisadas; debe regenerarse si
//! `Cargo.lock` cambia (una prueba lo contrasta con el lockfile
//! embebido). Cada entrada: nombre, versión exacta, licencia
//! declarada y checksum SHA-256 del paquete en crates.io tal como
//! lo fija `Cargo.lock`. Incluye dependencias de compilación y de
//! desarrollo (`rcgen`, solo pruebas) y las de otras plataformas
//! que el lockfile resuelve (p. ej. `windows-sys`), porque el SBOM
//! describe el árbol completo de suministro, no solo lo enlazado
//! en Linux. Motivo de cada dependencia directa y auditoría en
//! `docs/DEPENDENCIAS.md`.

/// Dependencias (directas y transitivas) de `zorc`:
/// `(nombre, versión, licencia, checksum de Cargo.lock)`.
pub const DEPENDENCIAS_ZORC: &[(&str, &str, &str, &str)] = &[
    (
        "aead",
        "0.6.1",
        "MIT OR Apache-2.0",
        "1973cfbc1a2daf9cf550e74e1f088c28e7f7d8c1e1418fb6c9dc5184b7e84c99",
    ),
    (
        "base64",
        "0.22.1",
        "MIT OR Apache-2.0",
        "72b3254f16251a8381aa12e40e3c4d2f0199f8c6508fbecb9d91f575e0fbb8c6",
    ),
    (
        "block-buffer",
        "0.12.3",
        "MIT OR Apache-2.0",
        "43e7eabd7bc4da18c621ff9b7b3c6709f373bc4894616cdc37a72d4cf98b5e88",
    ),
    (
        "cc",
        "1.16.0",
        "MIT OR Apache-2.0",
        "7739e4728d64ba8d226aaa7b43327ae0f9c96845bd55e846e2611132900b3be4",
    ),
    (
        "cfg-if",
        "1.0.5",
        "MIT OR Apache-2.0",
        "4e7648175b45a9a48536d676f68d918270699102aa8dab5496df06904c914600",
    ),
    (
        "chacha20",
        "0.10.2",
        "MIT OR Apache-2.0",
        "65c35e4b699c7e15ccbe7ee35c005e4fc0a278d22238a2857e6ce2dadeda1b06",
    ),
    (
        "chacha20poly1305",
        "0.11.0",
        "Apache-2.0 OR MIT",
        "9b89e1c441e926b9c82a8d023f6e1b7ae0adcfaa7d621814e4d60789bac751cb",
    ),
    (
        "cipher",
        "0.5.3",
        "MIT OR Apache-2.0",
        "45b4c992923b8e9b6bbf40cbc26a6e531c07c128d8baf2ec9ff67fddbfaf88b5",
    ),
    (
        "cmov",
        "0.5.4",
        "Apache-2.0 OR MIT",
        "0c9ea0ac24bc397ab3c98583a3c9ba74fa56b09a4449bbe172b9b1ddb016027a",
    ),
    (
        "cpufeatures",
        "0.3.2",
        "MIT OR Apache-2.0",
        "792875f53bfca91efff5671af88fdc4e2522c9f2252002f23045316c3aaaba4f",
    ),
    (
        "crypto-common",
        "0.2.2",
        "MIT OR Apache-2.0",
        "ce6e4c961d6cd6c9a86db418387425e8bdeaf05b3c8bc1411e6dca4c252f1453",
    ),
    (
        "ctutils",
        "0.4.9",
        "Apache-2.0 OR MIT",
        "46e5308b8efe0682b61acf9a49226e64aadfad52dfe9d6e21566550b0bc3ae13",
    ),
    (
        "curve25519-dalek",
        "5.1.1",
        "BSD-3-Clause",
        "6c9d0676e79dd3ef3a892be92b0f85c903a7a26b8ddd51f6af3eee884bfcdb57",
    ),
    (
        "curve25519-dalek-derive",
        "0.1.1",
        "MIT/Apache-2.0",
        "f46882e17999c6cc590af592290432be3bce0428cb0d5f8b6715e4dc7b383eb3",
    ),
    (
        "deranged",
        "0.5.9",
        "MIT OR Apache-2.0",
        "9e9de72ce2ad1f90dc62fa25f0f430ef85eb4b0d8fa0be4f30373bc40a21d28e",
    ),
    (
        "digest",
        "0.11.3",
        "MIT OR Apache-2.0",
        "f1dd6dbb5841937940781866fa1281a1ff7bd3bf827091440879f9994983d5c2",
    ),
    (
        "ed25519",
        "3.0.0",
        "Apache-2.0 OR MIT",
        "29fcf32e6c73d1079f83ab4d782de2d81620346a5f38c6237a86a22f8368980a",
    ),
    (
        "ed25519-dalek",
        "3.0.0",
        "BSD-3-Clause",
        "6ebaa1a2bf1290ab3bfe5a7b771d050ebffab2711c19a81691c683a5144a25de",
    ),
    (
        "enumflags2",
        "0.7.12",
        "MIT OR Apache-2.0",
        "1027f7680c853e056ebcec683615fb6fbbc07dbaa13b4d5d9442b146ded4ecef",
    ),
    (
        "enumflags2_derive",
        "0.7.12",
        "MIT OR Apache-2.0",
        "67c78a4d8fdf9953a5c9d458f9efe940fd97a0cab0941c075a813ac594733827",
    ),
    (
        "fiat-crypto",
        "0.3.0",
        "MIT OR Apache-2.0 OR BSD-1-Clause",
        "64cd1e32ddd350061ae6edb1b082d7c54915b5c672c389143b9a63403a109f24",
    ),
    (
        "find-msvc-tools",
        "0.1.18",
        "MIT OR Apache-2.0",
        "4bdf85a5bc8b49a7a104626cda0d7687a65acf630529b5486b88f92a0d1160c1",
    ),
    (
        "getrandom",
        "0.2.17",
        "MIT OR Apache-2.0",
        "ff2abc00be7fca6ebc474524697ae276ad847ad0a6b3faa4bcb027e9a4614ad0",
    ),
    (
        "hmac",
        "0.13.0",
        "MIT OR Apache-2.0",
        "6303bc9732ae41b04cb554b844a762b4115a61bfaa81e3e83050991eeb56863f",
    ),
    (
        "hybrid-array",
        "0.4.16",
        "MIT OR Apache-2.0",
        "bddab54b28b8a2c2c8b5c976a5a325b3f166910cf5b0f64f0a415e9317072a89",
    ),
    (
        "inout",
        "0.2.6",
        "MIT OR Apache-2.0",
        "3a580c13f0ffc335ef42dd3f6b1a41b726051c5e1656d9a3aa6fddb3c5dfbbf9",
    ),
    (
        "landlock",
        "0.4.8",
        "MIT OR Apache-2.0",
        "03795bb5dba9d001e861618f7301289e3ad0bb146d0a8192ff5fd8b06d069087",
    ),
    (
        "libc",
        "0.2.192",
        "MIT OR Apache-2.0",
        "8cccbe505377e09edd634cc071be482879f2a2c6e8503a71693da34dba924308",
    ),
    (
        "num-conv",
        "0.2.2",
        "MIT OR Apache-2.0",
        "521739c6d2bac4aa25192232afe6841231376b2b26d4d9fae5ecf8ca5772e441",
    ),
    (
        "once_cell",
        "1.21.4",
        "MIT OR Apache-2.0",
        "9f7c3e4beb33f85d45ae3e3a1792185706c8e16d043238c593331cc7cd313b50",
    ),
    (
        "pem",
        "3.0.6",
        "MIT",
        "1d30c53c26bc5b31a98cd02d20f25a7c8567146caf63ed593a9d87b2775291be",
    ),
    (
        "poly1305",
        "0.9.1",
        "Apache-2.0 OR MIT",
        "6e2d0073b297041425c7c3df6eb4792d598a15323fe63346852b092eca02904c",
    ),
    (
        "powerfmt",
        "0.2.1",
        "MIT OR Apache-2.0",
        "4a6394b9e965e73d0a289ee54f589087e2c676aedf60885baf52c76b771e4958",
    ),
    (
        "proc-macro2",
        "1.0.112",
        "MIT OR Apache-2.0",
        "98498feb02bb59e43915480cf71e8e2f2fa2e787c29705f563aab7b4a7916263",
    ),
    (
        "quote",
        "1.0.47",
        "MIT OR Apache-2.0",
        "1fbf4db142a473a8d80c26bbf18454ed458bf8d26c8219c331daecfdbd079001",
    ),
    (
        "rand_core",
        "0.6.4",
        "MIT OR Apache-2.0",
        "ec0be4795e2f6a28069bec0b5ff3e2ac9bafc99e6a9a7dc3547996c5c816922c",
    ),
    (
        "rcgen",
        "0.13.2",
        "MIT OR Apache-2.0",
        "75e669e5202259b5314d1ea5397316ad400819437857b90861765f24c4cf80a2",
    ),
    (
        "ring",
        "0.17.14",
        "Apache-2.0 AND ISC",
        "a4689e6c2294d81e88dc6261c768b63bc4fcdb852be6d1352498b114f61383b7",
    ),
    (
        "rustc_version",
        "0.4.1",
        "MIT OR Apache-2.0",
        "cfcb3a22ef46e85b45de6ee7e79d063319ebb6594faafcf1c225ea92ab6e9b92",
    ),
    (
        "rustls",
        "0.23.49",
        "Apache-2.0 OR ISC OR MIT",
        "4f50569e424c72a5b49c9f321ca3ecde65f8eb362d4e4c97d651575eb6bec11f",
    ),
    (
        "rustls-pki-types",
        "1.16.0",
        "MIT OR Apache-2.0",
        "102f35f7de7b06d8c61f1cff6592f5253e0dea431c74867aad5dfd70f44663fb",
    ),
    (
        "rustls-webpki",
        "0.103.17",
        "ISC",
        "e3a0760a887c14823fca5a1c970b01d47c328c696c0c64829d1df50e8f853fd5",
    ),
    (
        "seccompiler",
        "0.4.0",
        "Apache-2.0 OR BSD-3-Clause",
        "345a3e4dddf721a478089d4697b83c6c0a8f5bf16086f6c13397e4534eb6e2e5",
    ),
    (
        "semver",
        "1.0.28",
        "MIT OR Apache-2.0",
        "8a7852d02fc848982e0c167ef163aaff9cd91dc640ba85e263cb1ce46fae51cd",
    ),
    (
        "serde_core",
        "1.0.230",
        "MIT OR Apache-2.0",
        "10d1b8f4d9b0d838d1d99669695e4f1624eee663c864b8082bf19e9ee97d9d28",
    ),
    (
        "serde_derive",
        "1.0.230",
        "MIT OR Apache-2.0",
        "b0ae7ca74a3d1f19b1f0505dd53c9be96d8f4b54175516764124da7422cfb85e",
    ),
    (
        "sha2",
        "0.11.3",
        "MIT OR Apache-2.0",
        "820083d430c52864bf834423fc988cbcf61685d6f9d22a765a64e3f6cfe3521c",
    ),
    (
        "shlex",
        "2.0.1",
        "MIT OR Apache-2.0",
        "f8fadd59c855ef2080decdef8ff161eb6661b86933c9d82e5ba29dc602a55aba",
    ),
    (
        "signature",
        "3.0.0",
        "Apache-2.0 OR MIT",
        "28d567dcbaf0049cb8ac2608a76cd95ff9e4412e1899d389ee400918ca7537f5",
    ),
    (
        "subtle",
        "2.6.1",
        "BSD-3-Clause",
        "13c2bddecc57b384dee18652358fb23172facb8a2c51ccc10d74c157bdea3292",
    ),
    (
        "syn",
        "2.0.119",
        "MIT OR Apache-2.0",
        "872831b642d1a07999a962a351ed35b955ea2cfc8f3862091e2a240a84f17297",
    ),
    (
        "syn",
        "3.0.10",
        "MIT OR Apache-2.0",
        "4ae9ccbea3a7b0b09443036490c8f34a8b1b760fd345e5c0dae0aac718faea79",
    ),
    (
        "thiserror",
        "2.0.24",
        "MIT OR Apache-2.0",
        "c21300cb2a837045128c2d4c73955e9e85128ad08d789c1b41c24ee1b116d8d6",
    ),
    (
        "thiserror-impl",
        "2.0.24",
        "MIT OR Apache-2.0",
        "a34eeede7ab47a68da2c8682932c532f95f05d48040854615b1abea0beb3f2a1",
    ),
    (
        "time",
        "0.3.55",
        "MIT OR Apache-2.0",
        "cdb87b95ec50ddfa440816d227a17b2ccbdda963a316a727fda0fc4334f7d134",
    ),
    (
        "time-core",
        "0.1.9",
        "MIT OR Apache-2.0",
        "9e1c906769ad99c88eaa54e728060edef082f8e358ff32030cb7c7d315e81109",
    ),
    (
        "typenum",
        "1.20.1",
        "MIT OR Apache-2.0",
        "b6f5e870be6c3b371b77fe0ee0bafb859fa4964b4404c27de1d380043c4dda20",
    ),
    (
        "unicode-ident",
        "1.0.27",
        "(MIT OR Apache-2.0) AND Unicode-3.0",
        "a2c754d6c33795a1c324727428e5a7dedb5b06195f9890bdbcba760d3e246563",
    ),
    (
        "universal-hash",
        "0.6.1",
        "MIT OR Apache-2.0",
        "f4987bdc12753382e0bec4a65c50738ffaabc998b9cdd1f952fb5f39b0048a96",
    ),
    (
        "untrusted",
        "0.9.0",
        "ISC",
        "8ecb6da28b8a351d773b68d5825ac39017e680750f980f3a1a85cd8dd28a47c1",
    ),
    (
        "wasi",
        "0.11.1+wasi-snapshot-preview1",
        "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT",
        "ccf3ec651a847eb01de73ccad15eb7d99f80485de043efb2f370cd654f4ea44b",
    ),
    (
        "webpki-roots",
        "1.0.12",
        "CDLA-Permissive-2.0",
        "7265c9301c16a8711c992c2d8da90ee77ef54b1ed51482d6dfeb00dc756b1297",
    ),
    (
        "windows-sys",
        "0.52.0",
        "MIT OR Apache-2.0",
        "282be5f36a8ce781fad8c8ae18fa3f9beff57ec1b52cb3de0789201425d9a33d",
    ),
    (
        "windows-targets",
        "0.52.6",
        "MIT OR Apache-2.0",
        "9b724f72796e036ab90c1021d4780d4d3d648aca59e491e6b98e725b84e99973",
    ),
    (
        "windows_aarch64_gnullvm",
        "0.52.6",
        "MIT OR Apache-2.0",
        "32a4622180e7a0ec044bb555404c800bc9fd9ec262ec147edd5989ccd0c02cd3",
    ),
    (
        "windows_aarch64_msvc",
        "0.52.6",
        "MIT OR Apache-2.0",
        "09ec2a7bb152e2252b53fa7803150007879548bc709c039df7627cabbd05d469",
    ),
    (
        "windows_i686_gnu",
        "0.52.6",
        "MIT OR Apache-2.0",
        "8e9b5ad5ab802e97eb8e295ac6720e509ee4c243f69d781394014ebfe8bbfa0b",
    ),
    (
        "windows_i686_gnullvm",
        "0.52.6",
        "MIT OR Apache-2.0",
        "0eee52d38c090b3caa76c563b86c3a4bd71ef1a819287c19d586d7334ae8ed66",
    ),
    (
        "windows_i686_msvc",
        "0.52.6",
        "MIT OR Apache-2.0",
        "240948bc05c5e7c6dabba28bf89d89ffce3e303022809e73deaefe4f6ec56c66",
    ),
    (
        "windows_x86_64_gnu",
        "0.52.6",
        "MIT OR Apache-2.0",
        "147a5c80aabfbf0c7d901cb5895d1de30ef2907eb21fbbab29ca94c5b08b1a78",
    ),
    (
        "windows_x86_64_gnullvm",
        "0.52.6",
        "MIT OR Apache-2.0",
        "24d5b23dc417412679681396f2b49f3de8c1473deb516bd34410872eff51ed0d",
    ),
    (
        "windows_x86_64_msvc",
        "0.52.6",
        "MIT OR Apache-2.0",
        "589f6da84c646204747d1270a2a5661ea66ed1cced2631d546fdfb155959f9ec",
    ),
    (
        "yasna",
        "0.5.2",
        "MIT OR Apache-2.0",
        "e17bb3549cc1321ae1296b9cdc2698e2b6cb1992adfa19a8c72e5b7a738f44cd",
    ),
    (
        "zeroize",
        "1.9.2",
        "Apache-2.0 OR MIT",
        "85ccff8a4805aba1eaa4cd4afcd49f7557dd2cf5fd79ffc37f8959466effc5aa",
    ),
];
