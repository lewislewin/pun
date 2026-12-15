<?php

namespace MixinPropertiesDynamic;

class Query
{
    /** @var string */
    public $from = '';
}

/** @mixin Query */
class Builder
{
    public function __get(string $name): mixed
    {
        return null;
    }
}

/** @mixin Builder */
class Model
{
    public function __get(string $name): mixed
    {
        return null;
    }
}

/** @mixin Query */
class Plain
{
}

/** @mixin Plain */
class OverPlain
{
    public function __get(string $name): mixed
    {
        return null;
    }
}

function read(Model $model, Builder $builder, Plain $plain, OverPlain $over): void
{
    \PHPStan\dumpType($model->from);
    \PHPStan\dumpType($builder->from);
    echo $plain->from;
    echo $over->from;
}
