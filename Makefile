wsl-report-bench:
	cargo bench --workspace && wslview target/criterion/report/index.html
wsl-bench-io:
	cargo bench -p raster-io && wslview target/criterion/report/index.html
