# C Compiler 

A partial implementation of a C compiler following Nora Sandler's book, *[Writing a C Compiler](https://norasandler.com/book/)*. This is the outcome of a learning exercise, not a practical compiler.

This compiler currently implements up to Chapter 14 in the book, which includes
- Local and global variables, including `static` and `extern`
- `int` and `long`, both `signed` and `unsigned`
- The floating point `double` type
- Pointers
- Arithmetic, logical and bitwise operations 
- All control flow statements, `if`, `else`, `while`, `do`, `for`, `switch`, `goto`
- Function calls

The following features are not implemented
- Arrays
- String constants, char types
- Void pointers and dynamic memory allocations
- Structs and unions

This compiler is not optimizing yet either.

## Example

This program prints the first 80 numbers in the Fibonacci sequence. Due to the lack of full C support, the definition for `putchar` is not included from `stdio.h` and is just placed at the top of the file instead.

```c
int putchar(int char);

unsigned long fibonacci(unsigned long num) {
    unsigned long prev1 = 1;
    unsigned long prev2 = 0;
    for (unsigned long i = 1; i < num; i++) {
        unsigned long current = prev1 + prev2;
        prev2 = prev1;
        prev1 = current;
    }
    return prev1;
}

int print_num(unsigned long num) {
    int has_printed = 0;
    unsigned long divider = 10000000000000000000;
    while (divider > 0) {
        int digit = (num / divider) % 10;
        divider /= 10;
        if (has_printed || digit != 0) {
            putchar(digit + 48);
            has_printed = 1;
        }
    }
    putchar(10);
}

int main(void) {
    for (int i=1; i<80; i++) {
        print_num(fibonacci(i));
    }
}
```

## Setup

1. Install Rust
2. (Optional) Clone `https://github.com/nlsandler/writing-a-c-compiler-tests` into a top level directory called `tests`. See other requirements in the test repo README, which are basically Python 3.8+ and an existing C compiler aliased to `gcc`.

## Building

To build, run `cargo build`.

There are 2 targets
- `dc`: Is the compiler driver, which takes a C file and produces an object file or executable.
- `dcc`: Is the compiler, which takes a preprocessed C file (`.i`) and compiles it to assembly (`.s`) 
Run with argument `--help` to see available arguments.

For example, to run the compiler driver to compile `main.c`
```
cargo run --bin dcc -- main.c
```

## Running Tests

To run the compiler against the test suite, run `test.sh` followed by the chapter. You can also target specific stages by passing `--stage <STAGE>` as well. All extra credit tests currently supported are enabled by the script.

For example, to test up to chapter 14
```
./test.sh 14
```
