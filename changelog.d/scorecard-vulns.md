### Security
- Paired connections and SSH use curve25519-dalek 5.1.0, which fixes a wrong result of the AVX-512 backend on x86_64 (RUSTSEC-2026-0620), and snow 0.10.3 with stricter length checks in the Noise handshake (#PR)
