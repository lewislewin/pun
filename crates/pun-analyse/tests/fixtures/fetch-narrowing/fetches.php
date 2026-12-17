<?php

declare(strict_types=1);

namespace FetchNarrowing;

interface Customer
{
    public function key(): int;
}

interface Tool
{
    public function handle(): void;
}

final class Asserts
{
    /**
     * @phpstan-assert true $condition
     */
    public static function isTrue(mixed $condition): void
    {
    }

    /**
     * @phpstan-assert !null $actual
     */
    public static function notNull(mixed $actual): void
    {
    }
}

final class Holder
{
    public Tool $tool;

    public ?Holder $next = null;

    public function __construct(Tool $tool)
    {
        $this->tool = $tool;
    }

    // isset() on a fetch by a variable name makes that fetch known, whatever constant strings the name holds
    public function copy(Customer $customer, \stdClass $out): void
    {
        foreach (['first_name', 'email'] as $attribute) {
            if (isset($customer->{$attribute})) {
                $out->{$attribute} = $customer->{$attribute};
            }
            echo $customer->{$attribute};
        }
    }

    // an assigned fetch by a variable name is known until the variable changes or an impure call on the receiver
    public function assigned(Holder $o, bool $x): mixed
    {
        $field = $x ? 'one' : 'two';
        $o->{$field} = true;
        echo $o->{$field};
        $o->touch();
        echo $o->{$field};
        $o->{$field} = true;
        $field = 'three';

        return $o->{$field};
    }

    public function touch(): void
    {
        echo 1;
    }

    // a truthy `?->` fetch makes the `->` fetch known, a falsey one does not
    public function nullsafe(?Holder $h): mixed
    {
        echo $h?->other ? $h->other : null;
        echo (! empty($h?->nope) && $h->nope);
        echo isset($h?->set) ? $h->set : null;
        echo $h?->gone ? null : $h->gone;

        return $h?->next ? $h->next->missing : null;
    }

    // method_exists() narrows a property fetch as it does a variable
    public function fetched(): mixed
    {
        return method_exists($this->tool, 'name') ? $this->tool->name() : $this->tool->title();
    }

    // assert() and `@phpstan-assert` tags narrow the statements after them
    public function asserted(Tool $tool, Holder $h): mixed
    {
        assert($tool instanceof Tool && method_exists($tool, 'name'));
        echo $tool->name();
        Asserts::isTrue(method_exists($tool, 'title'));
        echo $tool->title();
        Asserts::notNull($h->missing);
        echo $h->missing;
        Asserts::isTrue(isset($h->other));

        return $h->other;
    }

    // a `?->` fetch compared with null may be the null itself, so the `->` fetch stays unknown
    public function compared(?Holder $h): mixed
    {
        if ($h?->eq === null) {
            return $h->eq;
        }

        return null;
    }
}
