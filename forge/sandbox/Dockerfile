# syntax=docker/dockerfile:1
# Valknut Forge compile/test sandbox (budget-friendly Linux builder)
FROM rust:1.83-bookworm

RUN apt-get update && apt-get install -y --no-install-recommends \
    cmake ninja-build clang lld gdb qemu-system-x86 \
    xorriso mtools gdisk \
    python3 python3-pip git make \
    && rm -rf /var/lib/apt/lists/*

RUN rustup target add x86_64-unknown-none

WORKDIR /workspace
# Mount the repo at runtime: docker run --rm -v ${PWD}:/workspace valknut-forge-sandbox ...

CMD ["bash"]
