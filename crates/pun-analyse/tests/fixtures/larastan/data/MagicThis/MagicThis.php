<?php

namespace MagicThis;

class Delegating
{
    public function __get(string $key): mixed
    {
        return null;
    }

    public function colour(): mixed
    {
        return $this->colour;
    }
}

class Plain
{
    public function colour(): mixed
    {
        return $this->colour;
    }
}

class Forwarding
{
    /**
     * @param  array<int, mixed>  $parameters
     */
    public function __call(string $method, array $parameters): mixed
    {
        return null;
    }

    public function key(): mixed
    {
        return $this->getKey();
    }
}
