COMPOSE := docker compose -f dev/compose.yaml

.PHONY: dev watch build lint test up down logs clean fmt check typecheck

dev: 
	cargo run
build: 
	cargo build --release
fmt:
	cargo fmt 

check: 
	cargo check
lint:
	cargo clippy -- -D warnings
test: 
	cargo test

typecheck: fmt check  lint test
up: 
	$(COMPOSE) up --build

down:
	$(COMPOSE) down

logs:
	$(COMPOSE) logs -f backend

clean:
	cargo clean 
	$(COMPOSE) down -v

