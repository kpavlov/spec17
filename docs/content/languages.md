---
title: Languages and test frameworks
linkTitle: Languages
weight: 25
seoTitle: Requirement tags for pytest, JUnit, Jest and more
description: See how spec17 recognizes test files and tags in Python, Java, Kotlin, TypeScript, Go, Rust and Swift. Troubleshoot missing tests.
---

spec17 matches file paths and test declarations using 20 built-in language profiles. A profile can cover several languages. The examples below show common patterns the scanner recognizes.

## Tag a test

Suppose your Markdown spec contains this requirement.

```md
- **GRT-01** MUST greet a person by name.
```

Choose the example for your test suite. Each snippet assumes your usual imports, test setup and a `greet` function. Run `spec17 trace GRT-01` to check that the test appears under **tests**.

### Python · pytest

`tests/test_greeter.py`

```python
def test_greets_by_name():
    """[GRT-01] greets by name"""
    assert greet("Ada") == "Hello, Ada!"
```

### JavaScript and TypeScript · Jest or Vitest

`tests/greeter.test.ts` or `tests/greeter.spec.js`

```typescript
it("[GRT-01] greets by name", () => {
  expect(greet("Ada")).toBe("Hello, Ada!");
});
```

### Java · JUnit

`tests/GreeterTest.java`

```java
@Test
@DisplayName("[GRT-01] greets by name")
void greetsByName() {
    assertEquals("Hello, Ada!", greet("Ada"));
}
```

### Kotlin · JUnit

`tests/GreeterTest.kt`

```kotlin
@Test
fun `[GRT-01] greets by name`() {
    assertEquals("Hello, Ada!", greet("Ada"))
}
```

### Go · testing

`tests/greeter_test.go`

```go
// [GRT-01]
func TestGreetsByName(t *testing.T) {
    if got := greet("Ada"); got != "Hello, Ada!" {
        t.Errorf("unexpected greeting %q", got)
    }
}
```

### Rust · cargo test

`tests/greeter.rs` or an inline test module in `src/`

```rust
#[test]
#[doc = "[GRT-01]"]
fn greets_by_name() {
    assert_eq!(greet("Ada"), "Hello, Ada!");
}
```

#### Cargo targets with `harness = false`

Declare the target in the nearest `Cargo.toml` under `[[test]]`.

```toml
[[test]]
name = "greeter"
harness = false
```

`tests/greeter.rs`

```rust
fn main() {
    greets_by_name();
}

fn greets_by_name() {
    // [GRT-01]
    assert_eq!(greet("Ada"), "Hello, Ada!");
}
```

Spec17 lists one case at the file's crate-level `fn main`. It looks for tags and assertions throughout that file, including helpers defined there. The report lists comment tags as `comment-tagged` for review. Run `cargo test --test greeter` to execute the target.

Spec17 matches an explicit `path`, or looks for `tests/<name>.rs` and `tests/<name>/main.rs` when `path` is omitted. If you use custom test roots, include the target file in a scanned folder. Keep `fn` and `main` on the same line. Discovery does not expand macros or follow helpers into other files.

### Swift · Swift Testing

`tests/GreeterTests.swift`

```swift
@Test("[GRT-01] greets by name")
func greetsByName() {
    #expect(greet("Ada") == "Hello, Ada!")
}
```

## Other recognized patterns

| Language | Example path | Test declaration |
| --- | --- | --- |
| C and C++ | `tests/greeter.cpp` | `TEST`, `TEST_F`, `TEST_CASE` |
| C# | `tests/GreeterTests.cs` | `[Fact]`, `[Theory]`, `[Test]` |
| Dart | `test/greeter_test.dart` | `test`, `testWidgets` |
| Erlang | `tests/greeter_tests.erl` | `greet_test()` |
| Lua and Luau | `spec/greeter.lua` | `it`, `test` |
| Objective-C | `tests/GreeterTests.m` | `- (void)testGreeting` |
| Pascal | `tests/GreeterTests.pas` | `[Test]` |
| PHP | `tests/GreeterTest.php` | `public function testGreeting()` |
| R | `tests/test-greeter.R` | `test_that` |
| Ruby | `spec/greeter_spec.rb` | `it`, `specify`, `def test_greeting` |
| Scala | `tests/GreeterTest.scala` | `@Test` |
| Solidity | `tests/Greeter.t.sol` | `function testGreeting()` |
| SQL | `tests/greeter.sql` | `CREATE FUNCTION test_greeting` |
| Svelte | `greeter.test.svelte` | `it`, `test` |
| Visual Basic .NET | `tests/GreeterTests.vb` | `<TestMethod>` |

## If a test is missing

Open **Tests** in the dashboard. If the file is missing, check the test folders and ignore rules. If only the test is missing, compare its declaration with the [built-in patterns](https://github.com/kpavlov/spec17/blob/main/core/resources/profiles.toml). You can [customize a profile](../specs/#language-profiles) in `spec17.json`.

A tag in a comment attached to a test, as in the Go example, appears separately in the report. See [test tag diagnostics](../specs/#problems-in-the-report) for disabled tests and missing assertions.
