<?php

namespace InheritedOffsetSet;

/**
 * @template TKey of array-key
 * @template TValue
 * @implements \ArrayAccess<TKey, TValue>
 */
class Items implements \ArrayAccess
{
    /** @param TKey $offset */
    public function offsetExists(mixed $offset): bool
    {
        return true;
    }

    /**
     * @param TKey $offset
     * @return TValue
     */
    public function offsetGet(mixed $offset): mixed
    {
        throw new \LogicException();
    }

    /**
     * @param TKey|null $offset
     * @param TValue $value
     */
    public function offsetSet(mixed $offset, mixed $value): void {}

    /** @param TKey $offset */
    public function offsetUnset(mixed $offset): void {}
}

/** @extends Items<int, string> */
class Lines extends Items {}

/**
 * @template TModel
 * @extends Items<int, TModel>
 */
class Models extends Items {}

/** @param Models<string> $models */
function read(Lines $lines, Models $models): void
{
    echo $lines['spa'];
    echo $lines[1];
    echo $models['spa'];
    echo $models[1];
}
