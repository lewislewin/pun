<?php

namespace PunBuilderOverrides;

use App\User;
use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Collection;
use Illuminate\Database\Eloquent\Model;

use function PHPStan\Testing\assertType;

class SearchBuilder extends Builder
{
    /**
     * @param  array<string>  $columns
     * @return Collection|static[]
     */
    public function get($columns = ['*'])
    {
        return new Collection();
    }
}

class Listing extends Model
{
    /** @return Collection|static[] */
    public static function everything()
    {
        return new Collection();
    }
}

/** @param Builder<User> $users */
function test(SearchBuilder $search, Builder $users): void
{
    assertType('Illuminate\Database\Eloquent\Collection<int, PunBuilderOverrides\SearchBuilder>', $search->get());
    assertType('Illuminate\Database\Eloquent\Collection<int, App\User>', $users->get());
    assertType('Illuminate\Database\Eloquent\Collection<int, PunBuilderOverrides\Listing>', Listing::everything());
}
