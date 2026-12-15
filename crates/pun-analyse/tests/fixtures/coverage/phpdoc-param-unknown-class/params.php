<?php

namespace Vendor\Http {
    class Request
    {
        public function query(): string
        {
            return '';
        }
    }
}

namespace Vendor\Controllers {
    use Vendor\Http\Request;

    class Base
    {
        /**
         * @param Vendor\Http\Request $request
         */
        public function logout(Request $request): string
        {
            \PHPStan\dumpType($request);

            return $request->query();
        }

        /**
         * @param Missing|null $request
         */
        public function nullable(?Request $request): void
        {
            \PHPStan\dumpType($request);
        }
    }

    class Child extends Base
    {
        public function logout(Request $request): string
        {
            \PHPStan\dumpType($request);

            return parent::logout($request);
        }
    }
}
