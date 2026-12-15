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
