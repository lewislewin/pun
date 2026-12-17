<?php

namespace PunWrittenRelationHints;

use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Relations\HasMany;
use function PHPStan\Testing\assertType;

function load(Builder $builder): void
{
    $builder->with(['things' => function (HasMany $query): void {
        assertType('Illuminate\Database\Eloquent\Relations\HasMany', $query);
    }]);
    $builder->with(['things' => fn (HasMany $query) => assertType('Illuminate\Database\Eloquent\Relations\HasMany', $query)]);
}
