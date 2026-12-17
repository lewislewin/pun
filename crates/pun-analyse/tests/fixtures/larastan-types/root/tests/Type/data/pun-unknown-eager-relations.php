<?php

namespace PunUnknownEagerRelations;

use App\User;
use Illuminate\Database\Eloquent\Builder;

use function PHPStan\Testing\assertType;

class Test
{
    public function raw(Builder $builder): void
    {
        $builder->with(['anything' => function ($query): void {
            assertType('Illuminate\Database\Eloquent\Relations\Relation<*, *, *>', $query);
        }]);
        $builder->with('anything', function ($query): void {
            assertType('Illuminate\Database\Eloquent\Relations\Relation<*, *, *>', $query);
        });
    }

    /** @param Builder<User> $builder */
    public function missing(Builder $builder): void
    {
        $builder->with(['missing' => function ($query): void {
            assertType('Illuminate\Database\Eloquent\Relations\Relation<*, *, *>', $query);
        }]);
    }
}
