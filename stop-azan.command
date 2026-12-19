#!/bin/bash
# Hentikan suara azan yang sedang berbunyi. Klik dua kali file ini.
pkill afplay && echo "Azan dihentikan." || echo "Tidak ada azan yang berbunyi."
