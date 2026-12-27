.PHONY: setup dev build test run benchmark diagnose frontend

ROOT := $(abspath .)
BACKEND := $(ROOT)/backend
FRONTEND := $(ROOT)/frontend

setup:
	./tools/setup.sh

diagnose:
	./tools/diagnose.sh

frontend:
	cd $(FRONTEND) && npm install && npm run build

build: frontend
	cd $(BACKEND) && cargo build --release

test:
	cd $(BACKEND) && cargo test

dev:
	./tools/dev.sh

run:
	cd $(BACKEND) && cargo run --release -- --config $(ROOT)/configs/default.json --frontend $(FRONTEND)/dist

benchmark:
	./tools/benchmark.sh
