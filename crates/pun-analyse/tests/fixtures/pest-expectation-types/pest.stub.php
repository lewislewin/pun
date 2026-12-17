<?php

// The parts of pestphp/pest 5 the fixture calls, with their PHPDoc.

namespace Pest {
    /**
     * @template TValue
     *
     * @property OppositeExpectation $not Creates the opposite expectation.
     *
     * @mixin Mixins\Expectation<TValue>
     */
    final class Expectation
    {
        /**
         * @param  TValue  $value
         */
        public function __construct(public mixed $value) {}

        /**
         * @return Expectations\OppositeExpectation<TValue>
         */
        public function not(): Expectations\OppositeExpectation
        {
            return new Expectations\OppositeExpectation($this);
        }

        /**
         * @param  array<int, mixed>  $parameters
         */
        public function __call(string $method, array $parameters): mixed
        {
            return null;
        }

        public function __get(string $name): mixed
        {
            return null;
        }
    }
}

namespace Pest\Mixins {
    /**
     * @template TValue
     */
    final class Expectation
    {
        /**
         * @return self<TValue>
         */
        public function toBe(mixed $expected, string $message = ''): self
        {
            return $this;
        }

        /**
         * @param  class-string  $class
         * @return self<TValue>
         */
        public function toBeInstanceOf(string $class, string $message = ''): self
        {
            return $this;
        }

        /**
         * @return self<TValue>
         */
        public function toBeString(string $message = ''): self
        {
            return $this;
        }

        /**
         * @return self<TValue>
         */
        public function toBeNull(string $message = ''): self
        {
            return $this;
        }
    }
}

namespace Pest\Expectations {
    use Pest\Expectation;

    /**
     * @template TOriginalValue
     * @template TValue
     *
     * @mixin Expectation<TOriginalValue>
     */
    final class HigherOrderExpectation
    {
        /**
         * @param  Expectation<TOriginalValue>  $original
         * @param  TValue  $value
         */
        public function __construct(private readonly Expectation $original, mixed $value) {}

        /**
         * @template TExpectValue
         *
         * @param  TExpectValue  $value
         * @return Expectation<TExpectValue>
         */
        public function and(mixed $value): Expectation
        {
            return new Expectation($value);
        }

        /**
         * @param  array<int, mixed>  $arguments
         * @return self<TOriginalValue, mixed>
         */
        public function __call(string $name, array $arguments): self
        {
            return $this;
        }
    }

    /**
     * @template TValue
     *
     * @mixin Expectation<TValue>
     */
    final readonly class OppositeExpectation
    {
        /**
         * @param  Expectation<TValue>  $original
         */
        public function __construct(private Expectation $original) {}

        /**
         * @param  array<int, mixed>  $arguments
         */
        public function __call(string $name, array $arguments): mixed
        {
            return null;
        }
    }
}

namespace {
    use Pest\Expectation;

    /**
     * @template TValue
     *
     * @param  TValue|null  $value
     * @return Expectation<TValue|null>
     */
    function expect(mixed $value = null): Expectation
    {
        return new Expectation($value);
    }
}
