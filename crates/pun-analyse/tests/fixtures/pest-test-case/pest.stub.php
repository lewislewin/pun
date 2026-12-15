<?php

// The parts of PHPUnit and pestphp/pest 5 the fixture calls, with their PHPDoc.

namespace PHPUnit\Framework {
    abstract class TestCase {}
}

namespace Pest\PendingCalls {
    use Closure;

    final class TestCall
    {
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

    final class DescribeCall {}

    final class UsesCall {}
}

namespace Pest\Support {
    final class HigherOrderTapProxy {}
}

namespace {
    use Pest\PendingCalls\DescribeCall;
    use Pest\PendingCalls\TestCall;
    use Pest\PendingCalls\UsesCall;
    use Pest\Support\HigherOrderTapProxy;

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
