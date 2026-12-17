<?php

namespace TemplateResolution;

/**
 * @template TKey of array-key
 * @template TValue
 */
class Box
{
    /**
     * @template TMapValue
     * @param callable(TValue, TKey): TMapValue $callback
     * @return static<TKey, TMapValue>
     */
    public function map(callable $callback)
    {
        throw new \LogicException();
    }

    /**
     * @template TWrapped
     * @param TWrapped $value
     * @return static<TKey, value-of<TWrapped>>
     */
    public function values($value)
    {
        throw new \LogicException();
    }

    /**
     * @param TValue $value
     * @return $this
     */
    public function push($value)
    {
        return $this;
    }

    /**
     * @return array<TKey, TValue>
     */
    public function all(): array
    {
        return [];
    }
}

interface Outcome
{
}

final class Plain
{
}

/**
 * @template T
 * @param T $value
 * @return list<T>
 */
function wrap($value): array
{
    return [$value];
}

/**
 * @param Box<int, int> $box
 * @param Box $raw
 */
function calls(Box $box, Box $raw, Outcome $outcome, Plain $plain): void
{
    $box->map(fn (int $value) => $outcome->missing);
    $box->values(1);
    $box->map(fn (int $value) => ['missing' => $outcome->missing])->all();
    \PHPStan\dumpType($box->map(fn (int $value) => $plain->missing));
    $box->map(fn (int $value) => $plain->missing)->all();
    $raw->push(['missing' => $plain->missing]);
    wrap($outcome->missing);
    \PHPStan\dumpType($plain->missing);
}
