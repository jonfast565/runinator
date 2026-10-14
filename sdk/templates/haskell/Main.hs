{-# LANGUAGE DeriveGeneric, OverloadedStrings #-}
module Main where
import Data.Aeson
import Data.Text (Text)
import GHC.Generics
import Runinator

data GreetingInput = GreetingInput {name :: Text} deriving (Generic)
instance FromJSON GreetingInput
data GreetingOutput = GreetingOutput {messageText :: Text} deriving (Generic)
instance ToJSON GreetingOutput where
 toJSON result = object ["message" .= messageText result]
greet :: GreetingInput -> Context -> IO GreetingOutput
greet input context = do
 message context "Preparing greeting"
 pure (GreetingOutput ("Hello " <> name input))
main :: IO ()
main = runAction "greet" greet
