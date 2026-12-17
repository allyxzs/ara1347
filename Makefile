.PHONY: build test demo serve grafico assets check clean
build:
	cargo build --release
test:
	cargo test
demo: build
	./bin/ara1347 demo
serve: build
	./bin/ara1347 serve
grafico: build
	./bin/ara1347 grafico assets/grafico.svg
assets:
	python3 tools/make_assets.py
check: test
	cargo build --release
	./bin/ara1347 grafico /tmp/ara1347-grafico-check.svg
	diff assets/grafico.svg /tmp/ara1347-grafico-check.svg
	./bin/ara1347 demo > /dev/null
	./bin/ara1347 archive exemplo/registros.json > /dev/null
clean:
	cargo clean
