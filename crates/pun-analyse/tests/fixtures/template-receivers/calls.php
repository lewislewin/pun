<?php

namespace TemplateReceivers;

/**
 * @template TKey of array-key
 * @template TValue
 */
class Box
{
    /**
     * @template TMakeKey of array-key
     * @template TMakeValue
     * @param iterable<TMakeKey, TMakeValue>|null $items
     * @return static<TMakeKey, TMakeValue>
     */
    public static function make($items = [])
    {
        throw new \LogicException();
    }

    /**
     * @template TConcatValue
     * @param iterable<array-key, TConcatValue> $source
     * @return static<TKey, TValue|TConcatValue>
     */
    public function concat($source)
    {
        throw new \LogicException();
    }
}

/**
 * @extends Box<int, string>
 */
class PlainBox extends Box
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

function anything(): object
{
    return new \stdClass();
}

/**
 * @param Box<int, string> $box
 * @param Box<int, mixed> $mixedBox
 * @param Box $raw
 * @param list<object> $objects
 */
function calls(Box $box, Box $mixedBox, Box $raw, array $objects, mixed $value): void
{
    $a = PlainBox::make($value);
    $b = $box->concat($value);
    $c = $mixedBox->concat($value);
    $d = $raw->concat($value);
    $object = anything();
    \PHPStan\dumpType($object->requests);
    $e = wrap($object->requests);
    $f = wrap($objects[0]->value);
    $g = wrap($object->fallback ?? null);
    if (isset($object->checked)) {
        $h = wrap($object->checked);
    }
}
