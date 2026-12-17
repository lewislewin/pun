<?php

// The parts of PHPUnit and pestphp/pest 5 the fixture calls, with their PHPDoc.

namespace PHPUnit\Framework {
    abstract class TestCase {}
}

namespace Pest\PendingCalls {
    use Closure;
    use Pest\Concerns\Testable;
    use Pest\Support\HigherOrderCallables;
    use PHPUnit\Framework\TestCase;

    /**
     * @mixin HigherOrderCallables|TestCase|Testable
     */
    final class TestCall
    {
        public function __get(string $name): self
        {
            return $this;
        }

        /**
         * @param  array<int, mixed>  $arguments
         */
        public function __call(string $name, array $arguments): self
        {
            return $this;
        }

        /**
         * @param  Closure|iterable<array-key, mixed>|string  $data
         */
        public function with(Closure|iterable|string ...$data): self
        {
            return $this;
        }

        public function group(string ...$groups): self
        {
            return $this;
        }
    }

    final class BeforeEachCall {}

    final class DescribeCall {}

    final class UsesCall {}
}

namespace Pest\Support {
    use Closure;
    use Pest\Expectation;

    final class HigherOrderTapProxy {}

    final readonly class HigherOrderCallables
    {
        public function __construct(private object $target) {}

        /**
         * @template TValue
         *
         * @param  (Closure():TValue)|TValue  $value
         * @return Expectation<TValue>
         */
        public function expect(mixed $value): Expectation
        {
            return new Expectation($value);
        }

        /**
         * @template TValue
         *
         * @param  callable|TValue  $value
         * @return Expectation<(callable(): mixed)|TValue>
         */
        public function and(mixed $value): Expectation
        {
            return new Expectation($value);
        }
    }
}

namespace Pest\Concerns {
    trait Testable {}
}

namespace Pest {
    /**
     * @template TValue
     */
    final class Expectation
    {
        /**
         * @param  TValue  $value
         */
        public function __construct(public mixed $value) {}
    }
}

namespace {
    use Pest\PendingCalls\BeforeEachCall;
    use Pest\PendingCalls\DescribeCall;
    use Pest\PendingCalls\TestCall;
    use Pest\PendingCalls\UsesCall;
    use Pest\Support\HigherOrderTapProxy;

    /**
     * @param-closure-this TestCall  $closure
     */
    function beforeEach(?Closure $closure = null): BeforeEachCall
    {
        return new BeforeEachCall;
    }

    function describe(string $description, Closure $tests): DescribeCall
    {
        return new DescribeCall;
    }

    /**
     * @param  class-string  ...$classAndTraits
     */
    function uses(string ...$classAndTraits): UsesCall
    {
        return new UsesCall;
    }

    /**
     * @param-closure-this TestCall  $closure
     *
     * @return ($description is string ? TestCall : HigherOrderTapProxy|TestCall)
     */
    function test(?string $description = null, ?Closure $closure = null): HigherOrderTapProxy|TestCall
    {
        return new TestCall;
    }

    /**
     * @param-closure-this TestCall  $closure
     */
    function it(string $description, ?Closure $closure = null): TestCall
    {
        return new TestCall;
    }
}
