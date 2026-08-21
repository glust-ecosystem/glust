#!/bin/bash
# Benchmark runner for Glust
# Runs Gleam programs on Erlang and transpiled Rust, compares outputs

set -e

BENCHMARK_DIR="$(dirname "$0")/src"
OUTPUT_DIR="$(dirname "$0")/output"
RUST_OUTPUT_DIR="$(dirname "$0")/rust_output"
GLUST_BIN="$HOME/.cargo/bin/glust"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

echo "=== Glust Benchmark Suite ==="
echo "Benchmark directory: $BENCHMARK_DIR"
echo "Output directory: $OUTPUT_DIR"
echo "Rust output directory: $RUST_OUTPUT_DIR"
echo "Glust binary: $GLUST_BIN"
echo ""

# Create output directories
mkdir -p "$OUTPUT_DIR"
mkdir -p "$RUST_OUTPUT_DIR"

# Find all .gleam benchmark files
BENCHMARKS=($(find "$BENCHMARK_DIR" -name "*.gleam" -not -path "*/cross_module/*" | sort))
CROSS_MODULE_BENCHMARKS=($(find "$(dirname "$0")/cross_module/src" -name "*.gleam" | sort))

echo "Found ${#BENCHMARKS[@]} single-file benchmarks"
echo "Found ${#CROSS_MODULE_BENCHMARKS[@]} cross-module benchmarks"
echo ""

# Function to run a single Gleam file on Erlang
run_gleam() {
    local file="$1"
    local output_file="$2"
    
    # Create a temporary Gleam project
    local temp_dir=$(mktemp -d)
    local project_name=$(basename "$file" .gleam)
    
    mkdir -p "$temp_dir/src"
    cp "$file" "$temp_dir/src/main.gleam"
    
    # Create minimal gleam.toml
    cat > "$temp_dir/gleam.toml" <<EOF
name = "$project_name"
version = "1.0.0"
target = "erlang"

[dependencies]
gleam_stdlib = "~> 0.35"
EOF
    
    cd "$temp_dir"
    gleam build 2>/dev/null
    gleam run 2>&1 | tee "$output_file"
    cd - >/dev/null
    
    # Cleanup
    rm -rf "$temp_dir"
}

# Function to run transpiled Rust
run_rust() {
    local file="$1"
    local output_file="$2"
    local bench_name=$(basename "$file" .gleam)
    local rust_dir="$RUST_OUTPUT_DIR/$bench_name"
    
    # Transpile with glust
    mkdir -p "$rust_dir"
    cd "$(dirname "$0")/.."
    "$GLUST_BIN" build --path "$(dirname "$file")" 2>&1 | tail -20
    
    # The generated project is in .glust/
    local project_dir=$(dirname "$file")
    local project_name=$(basename "$project_dir")
    local glust_output="$project_dir/.glust"
    
    if [ -d "$glust_output" ]; then
        cp -r "$glust_output" "$rust_dir"
        cd "$rust_dir"
        cargo run --quiet 2>&1 | tee "$output_file"
    else
        echo "ERROR: No .glust output found" > "$output_file"
        return 1
    fi
}

# Run single-file benchmarks
echo "=== Running Single-File Benchmarks ==="
passed=0
failed=0

for bench in "${BENCHMARKS[@]}"; do
    bench_name=$(basename "$bench" .gleam)
    echo -n "Running $bench_name... "
    
    gleam_output="$OUTPUT_DIR/${bench_name}_gleam.txt"
    rust_output="$RUST_OUTPUT_DIR/${bench_name}_rust.txt"
    
    run_gleam "$bench" "$gleam_output"
    gleam_status=$?
    
    run_rust "$bench" "$rust_output"
    rust_status=$?
    
    if [ $gleam_status -eq 0 ] && [ $rust_status -eq 0 ]; then
        # Compare outputs (normalize whitespace)
        gleam_normalized=$(cat "$gleam_output" | sed 's/[[:space:]]*$//' | tr -d '\r')
        rust_normalized=$(cat "$rust_output" | sed 's/[[:space:]]*$//' | tr -d '\r')
        
        if [ "$gleam_normalized" = "$rust_normalized" ]; then
            echo -e "${GREEN}PASS${NC}"
            ((passed++))
        else
            echo -e "${RED}FAIL${NC} (output mismatch)"
            echo "  Gleam output:"
            cat "$gleam_output" | head -20 | sed 's/^/  /'
            echo "  Rust output:"
            cat "$rust_output" | head -20 | sed 's/^/  /'
            ((failed++))
        fi
    else
        echo -e "${RED}FAIL${NC} (execution failed)"
        echo "  Gleam status: $gleam_status, Rust status: $rust_status"
        ((failed++))
    fi
done

echo ""
echo "=== Running Cross-Module Benchmarks ==="
for bench in "${CROSS_MODULE_BENCHMARKS[@]}"; do
    bench_name=$(basename "$bench" .gleam)
    echo -n "Running cross-module $bench_name... "
    
    gleam_output="$OUTPUT_DIR/${bench_name}_gleam.txt"
    rust_output="$RUST_OUTPUT_DIR/${bench_name}_rust.txt"
    
    # For cross-module, we need to run the whole package
    cross_module_dir="$(dirname "$0")/cross_module"
    
    # Run Gleam
    cd "$cross_module_dir"
    gleam run 2>&1 | tee "$gleam_output"
    gleam_status=$?
    
    # Run Rust
    cd "$(dirname "$0")/.."
    "$GLUST_BIN" build --path "$cross_module_dir" 2>&1 | tail -5
    local glust_output="$cross_module_dir/.glust"
    if [ -d "$glust_output" ]; then
        cp -r "$glust_output" "$RUST_OUTPUT_DIR/cross_module_$bench_name"
        cd "$RUST_OUTPUT_DIR/cross_module_$bench_name"
        cargo run --quiet 2>&1 | tee "$rust_output"
        rust_status=$?
    else
        rust_status=1
    fi
    
    if [ $gleam_status -eq 0 ] && [ $rust_status -eq 0 ]; then
        gleam_normalized=$(cat "$gleam_output" | sed 's/[[:space:]]*$//' | tr -d '\r')
        rust_normalized=$(cat "$rust_output" | sed 's/[[:space:]]*$//' | tr -d '\r')
        
        if [ "$gleam_normalized" = "$rust_normalized" ]; then
            echo -e "${GREEN}PASS${NC}"
            ((passed++))
        else
            echo -e "${RED}FAIL${NC} (output mismatch)"
            ((failed++))
        fi
    else
        echo -e "${RED}FAIL${NC} (execution failed)"
        ((failed++))
    fi
done

echo ""
echo "=== Summary ==="
echo -e "Passed: ${GREEN}$passed${NC}"
echo -e "Failed: ${RED}$failed${NC}"

if [ $failed -gt 0 ]; then
    exit 1
fi